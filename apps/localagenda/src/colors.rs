//! Calendar colors: the palette the Android app uses (so a calendar looks the same on both), `#RRGGBB`
//! parsing for the color a `calendar.json` carries, and the text color that reads on top of one.

use egui::Color32;

/// What a calendar without a color of its own gets, by its place in the list; the same eight the
/// Android app offers.
pub const PALETTE: [&str; 8] = ["#4F46E5", "#0B8F6B", "#D97706", "#DC2626", "#9333EA", "#0891B2", "#DB2777", "#65A30D"];

/// `#RRGGBB` (the `#` is optional) as a color; `None` when it is not six hex digits.
pub fn parse_hex(text: &str) -> Option<Color32> {
    let digits = text.trim().trim_start_matches('#');
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some(Color32::from_rgb(byte(0)?, byte(2)?, byte(4)?))
}

/// The color of the calendar at `index` whose file says `stored`.
pub fn calendar_color(stored: Option<&str>, index: usize) -> Color32 {
    stored.and_then(parse_hex).or_else(|| parse_hex(PALETTE[index % PALETTE.len()])).unwrap_or(Color32::GRAY)
}

/// `#RRGGBB` for a color, the form `calendar.json` stores.
pub fn to_hex(color: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
}

/// Black or white, whichever reads better on `background`.
pub fn text_on(background: Color32) -> Color32 {
    let lin = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let luminance = 0.2126 * lin(background.r()) + 0.7152 * lin(background.g()) + 0.0722 * lin(background.b());
    if luminance > 0.4 { Color32::from_rgb(20, 20, 26) } else { Color32::WHITE }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips_and_garbage_is_refused() {
        let c = parse_hex("#0B8F6B").unwrap();
        assert_eq!(to_hex(c), "#0B8F6B");
        assert_eq!(parse_hex("0b8f6b"), Some(c));
        for bad in ["", "#123", "#GGGGGG", "#1234567", "red"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_calendar_without_color_takes_the_palette_and_wraps() {
        assert_eq!(calendar_color(None, 1), parse_hex(PALETTE[1]).unwrap());
        assert_eq!(calendar_color(None, 9), parse_hex(PALETTE[1]).unwrap());
        assert_eq!(calendar_color(Some("bad"), 0), parse_hex(PALETTE[0]).unwrap());
    }

    #[test]
    fn text_contrasts_with_its_background() {
        assert_eq!(text_on(Color32::WHITE), Color32::from_rgb(20, 20, 26));
        assert_eq!(text_on(Color32::from_rgb(79, 70, 229)), Color32::WHITE);
    }
}
