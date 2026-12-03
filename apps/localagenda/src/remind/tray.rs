//! The agent's tray icon (Windows only: on Linux `tray-icon` would pull GTK 3 into the AppImage,
//! the suite's policy keeps it out). Ported from Local Utils (`tray.rs`, `tray_art.rs`).
//!
//! The glyph is drawn for each size the tray uses (16, 20, 24, 32 px; source in the studio's
//! `tray-icons`), dark on a light taskbar and white on a dark one. The icon lives on a thread of its
//! own with a message loop, which also checks the taskbar's theme and scale every second and swaps
//! the picture when either changes.

/// Sizes drawn, ascending.
pub const SIZES: [u32; 4] = [16, 20, 24, 32];

/// The taskbar's theme (`SystemUsesLightTheme`), not the app's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Taskbar {
    Light,
    Dark,
}

/// The registry value → the taskbar's theme. Without the value (old Windows, missing key) the
/// taskbar is dark, the system default.
pub fn taskbar_from(system_uses_light_theme: Option<u32>) -> Taskbar {
    match system_uses_light_theme {
        Some(v) if v != 0 => Taskbar::Light,
        _ => Taskbar::Dark,
    }
}

/// The drawing for the size the taskbar asks: the smallest that covers it (the shell scales down
/// better than up); above the largest, the largest.
pub fn pick_size(target: u32) -> u32 {
    SIZES.iter().copied().find(|&s| s >= target).unwrap_or(SIZES[SIZES.len() - 1])
}

/// The small-icon size at a DPI, when the system does not say: 16 px at 96 dpi.
pub fn small_icon_px(dpi: u32) -> u32 {
    (16 * dpi + 48) / 96
}

macro_rules! art {
    ($variant:literal, $size:literal) => {
        include_bytes!(concat!("../../icons/tray/", $variant, "-", $size, ".png"))
    };
}

/// The PNG for the taskbar and size asked. A light taskbar takes the dark glyph (`light-*`); a
/// dark one, the white glyph (`dark-*`).
pub fn png(bar: Taskbar, target: u32) -> &'static [u8] {
    match (bar, pick_size(target)) {
        (Taskbar::Light, 16) => art!("light", "16"),
        (Taskbar::Light, 20) => art!("light", "20"),
        (Taskbar::Light, 24) => art!("light", "24"),
        (Taskbar::Light, _) => art!("light", "32"),
        (Taskbar::Dark, 16) => art!("dark", "16"),
        (Taskbar::Dark, 20) => art!("dark", "20"),
        (Taskbar::Dark, 24) => art!("dark", "24"),
        (Taskbar::Dark, _) => art!("dark", "32"),
    }
}

/// What the tray asks the agent to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum TrayCmd {
    /// Open the Local Agenda window (a click on the icon, or "Open").
    Open,
    /// Stop the reminders agent until the next sign-in.
    Quit,
}

/// The menu's words, in the language of the agent's start.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Labels {
    pub tooltip: String,
    pub open: String,
    pub quit: String,
}

#[cfg(windows)]
pub use win::spawn;

#[cfg(windows)]
#[allow(unsafe_code)]
mod win {
    use std::sync::mpsc::{Sender, channel};
    use std::thread::JoinHandle;

    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, FindWindowW, GetMessageW, KillTimer, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SM_CXSMICON, SetTimer,
        TranslateMessage, WM_QUIT, WM_TIMER, WM_USER,
    };
    use windows::core::w;
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    use super::{Labels, Taskbar, TrayCmd, png, small_icon_px, taskbar_from};

    /// How often the thread checks the taskbar's theme and scale.
    const CHECK_MS: u32 = 1000;

    /// The taskbar's theme, read from the registry at each check (the user switches it live).
    fn taskbar() -> Taskbar {
        let value: Option<u32> = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|k| k.get_value("SystemUsesLightTheme"))
            .ok();
        taskbar_from(value)
    }

    /// The small-icon size at the scale of the taskbar's monitor (it changes when the taskbar moves
    /// or the scale changes).
    fn target_px() -> u32 {
        // SAFETY: reads a shell window and a system metric; no pointer of ours is passed.
        unsafe {
            let dpi = FindWindowW(w!("Shell_TrayWnd"), None).map(|h| GetDpiForWindow(h)).unwrap_or(0);
            let dpi = if dpi == 0 { 96 } else { dpi };
            match u32::try_from(GetSystemMetricsForDpi(SM_CXSMICON, dpi)) {
                Ok(px) if px > 0 => px,
                _ => small_icon_px(dpi),
            }
        }
    }

    fn icon(bar: Taskbar, target: u32) -> Option<Icon> {
        let data = eframe::icon_data::from_png_bytes(png(bar, target)).ok()?;
        Icon::from_rgba(data.rgba, data.width, data.height).ok()
    }

    /// The live tray icon on its thread. Dropping it ends the thread, which removes the icon.
    pub struct Host {
        thread_id: u32,
        join: Option<JoinHandle<()>>,
    }

    impl Drop for Host {
        fn drop(&mut self) {
            // SAFETY: a message without pointers to a thread of ours, which has had a queue since it started.
            let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    /// Puts the icon in the tray; its clicks and menu go to `to_agent`. `None`: the tray did not come up.
    pub fn spawn(labels: Labels, to_agent: Sender<TrayCmd>) -> Option<Host> {
        // The handlers are global to tray-icon: they serve the icon of the other thread.
        let tx = to_agent.clone();
        TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                let _ = tx.send(TrayCmd::Open);
            }
        }));
        MenuEvent::set_event_handler(Some(move |ev: MenuEvent| match ev.id.0.as_str() {
            "open" => {
                let _ = to_agent.send(TrayCmd::Open);
            }
            "quit" => {
                let _ = to_agent.send(TrayCmd::Quit);
            }
            _ => {}
        }));

        let (ready_tx, ready_rx) = channel::<Option<u32>>();
        let join = std::thread::Builder::new()
            .name("agenda-tray".into())
            .spawn(move || {
                let mut msg = MSG::default();
                // SAFETY: `msg` is ours; this only creates the thread's queue (the drop's `PostThreadMessageW` needs it).
                let _ = unsafe { PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE) };
                let mut shown = (taskbar(), target_px());
                // The menu and the icon are not `Send`: they are made on this thread.
                let open = MenuItem::with_id("open", labels.open.as_str(), true, None);
                let quit = MenuItem::with_id("quit", labels.quit.as_str(), true, None);
                let menu = Menu::new();
                let _ = menu.append(&open);
                let _ = menu.append(&quit);
                // The menu opens on a right click only: on a left click it would flash over the window being opened.
                let mut builder = TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(false).with_tooltip(labels.tooltip);
                if let Some(icon) = icon(shown.0, shown.1) {
                    builder = builder.with_icon(icon);
                }
                let tray = match builder.build() {
                    Ok(tray) => tray,
                    Err(e) => {
                        log::warn!("tray: cannot create the icon: {e}");
                        let _ = ready_tx.send(None);
                        return;
                    }
                };
                // SAFETY: no pointers.
                let _ = ready_tx.send(Some(unsafe { GetCurrentThreadId() }));
                // SAFETY: a thread timer (no window, no callback): it arrives as WM_TIMER in the queue.
                let timer = unsafe { SetTimer(None, 0, CHECK_MS, None) };
                loop {
                    // SAFETY: `msg` is ours; this loop serves tray-icon's hidden window.
                    let got = unsafe { GetMessageW(&mut msg, None, 0, 0) };
                    if got.0 <= 0 {
                        break;
                    }
                    if msg.message == WM_TIMER && msg.hwnd.is_invalid() {
                        let now = (taskbar(), target_px());
                        if now != shown {
                            if let Some(icon) = icon(now.0, now.1) {
                                let _ = tray.set_icon(Some(icon));
                            }
                            shown = now;
                        }
                        continue;
                    }
                    // SAFETY: a message from the `GetMessageW` above.
                    unsafe {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                // SAFETY: this thread's timer, made above.
                let _ = unsafe { KillTimer(None, timer) };
                drop(tray);
            })
            .ok()?;
        match ready_rx.recv() {
            Ok(Some(thread_id)) => Some(Host { thread_id, join: Some(join) }),
            _ => {
                let _ = join.join();
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_scale_gets_the_size_drawn_for_it() {
        for (target, size) in [(16, 16), (20, 20), (24, 24), (32, 32)] {
            assert_eq!(pick_size(target), size);
        }
        assert_eq!(pick_size(18), 20);
        assert_eq!(pick_size(28), 32, "175%");
        assert_eq!(pick_size(40), 32, "250%");
    }

    #[test]
    fn the_small_icon_follows_the_dpi() {
        assert_eq!(small_icon_px(96), 16);
        assert_eq!(small_icon_px(144), 24);
        assert_eq!(small_icon_px(192), 32);
    }

    #[test]
    fn the_registry_value_picks_the_taskbar_theme() {
        assert_eq!(taskbar_from(Some(1)), Taskbar::Light);
        assert_eq!(taskbar_from(Some(0)), Taskbar::Dark);
        assert_eq!(taskbar_from(None), Taskbar::Dark);
    }

    /// The mean brightness of the opaque pixels.
    fn ink(bytes: &[u8]) -> (u32, u32, u32) {
        let img = eframe::icon_data::from_png_bytes(bytes).unwrap();
        let lum: Vec<u32> =
            img.rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 200).map(|p| (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3).collect();
        assert!(!lum.is_empty(), "empty glyph");
        (img.width, img.height, lum.iter().sum::<u32>() / lum.len() as u32)
    }

    #[test]
    fn the_png_has_the_size_asked_and_contrasts_with_the_taskbar() {
        for size in SIZES {
            let (w, h, on_light) = ink(png(Taskbar::Light, size));
            assert_eq!((w, h), (size, size));
            assert!(on_light < 64, "a light taskbar needs a dark glyph ({size} px)");
            let (w, h, on_dark) = ink(png(Taskbar::Dark, size));
            assert_eq!((w, h), (size, size));
            assert!(on_dark > 192, "a dark taskbar needs a white glyph ({size} px)");
        }
    }
}
