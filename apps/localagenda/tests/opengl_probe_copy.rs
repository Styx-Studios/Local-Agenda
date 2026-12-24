//! The program started as `craft_platform::graphics::Launch` starts it to try the OpenGL driver: a copy with
//! `--probe-opengl-driver` alone on its command line. It has to answer in one line and end, having done nothing
//! else of `main`.
//!
//! No window and no agent may ever start here, not even with a `main` that forgets the probe: to such a `main` the
//! argument is an unknown option, refused (exit code 2) before anything with an effect. So the program is never run
//! here without an argument, nor with `--agent`. The app has no single-instance lock; the agent's, `agent.lock`, is
//! only taken with `--agent`.
#![cfg(windows)]

use std::{
    fs,
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

/// `craft_platform` doesn't publish the text of its answers, only what every one of them begins with.
const ANSWER: &str = "craft-opengl-probe:";
/// The copy ends by itself in 15 s, with a driver that hangs.
const DEADLINE: Duration = Duration::from_secs(20);

/// The copy, ended whatever becomes of the test.
struct Copy(Child);

impl Drop for Copy {
    fn drop(&mut self) {
        if let Err(why) = self.0.kill().and_then(|()| self.0.wait().map(|_| ())) {
            eprintln!("the copy could not be ended: {why}");
        }
    }
}

/// An empty profile, inside `target/`, gone with the test.
struct Profile(PathBuf);

impl Profile {
    fn new() -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("opengl-probe-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a profile for the test");
        Self(folder)
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        if let Err(why) = fs::remove_dir_all(&self.0) {
            eprintln!("left behind: {} ({why})", self.0.display());
        }
    }
}

#[test]
fn the_copy_that_tries_the_opengl_driver_answers_and_does_nothing_else() {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let profile = Profile::new();
    let settings = profile.0.join("settings");
    let mut command = Command::new(env!("CARGO_BIN_EXE_localagenda"));
    command.arg("--probe-opengl-driver").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW);
    for folder in ["APPDATA", "LOCALAPPDATA", "USERPROFILE"] {
        command.env(folder, &profile.0);
    }
    command.env("LOCALAGENDA_CONFIG_DIR", &settings);
    // As in the copy that `Launch` starts; and, should the program go past the probe, no update check.
    command.env("CRAFT_OPENGL_PROBE", "1").env("CRAFT_UPDATE_TEST_DIR", &profile.0);
    let mut copy = Copy(command.spawn().expect("the program starts"));
    let mut stdout = copy.0.stdout.take().expect("stdout is a pipe");
    let (tell, told) = mpsc::channel();
    thread::spawn(move || {
        let mut said = Vec::new();
        let read = stdout.read_to_end(&mut said).map(|_| String::from_utf8_lossy(&said).into_owned());
        // Nobody listens any more when the test already failed for the time.
        let _ = tell.send(read);
    });
    let started = Instant::now();
    let ended = loop {
        if let Some(status) = copy.0.try_wait().expect("the copy") {
            break status;
        }
        assert!(started.elapsed() < DEADLINE, "the copy did not end in {DEADLINE:?}");
        thread::sleep(Duration::from_millis(20));
    };
    let said = told.recv_timeout(Duration::from_secs(5)).expect("the pipe closes with the copy").expect("the pipe is read");
    assert!(said.lines().any(|line| line.starts_with(ANSWER)), "no answer ({ended}): {said:?}");
    assert!(!settings.exists(), "the copy made the settings folder");
}
