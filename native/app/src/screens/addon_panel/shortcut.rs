//! OptiScaler-style single Windows virtual-key codes, independent of platform input APIs.
use gpui::Keystroke;
pub fn encode(key: &Keystroke) -> Option<String> {
    if key.modifiers.control || key.modifiers.alt || key.modifiers.shift || key.modifiers.platform {
        return None;
    }
    let number = match key.key.as_str() {
        "insert" => 0x2d,
        "delete" => 0x2e,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "end" => 0x23,
        "home" => 0x24,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "enter" => 0x0d,
        "space" => 0x20,
        "tab" => 0x09,
        "backspace" => 0x08,
        value if value.starts_with('f') => {
            let n = value[1..].parse::<u32>().ok()?;
            if !(1..=24).contains(&n) {
                return None;
            }
            0x6f + n
        }
        value if value.len() == 1 && value.as_bytes()[0].is_ascii_alphanumeric() => {
            value.as_bytes()[0].to_ascii_uppercase() as u32
        }
        _ => return None,
    };
    Some(format!("0x{number:02X}"))
}
pub fn label(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.eq_ignore_ascii_case("auto") {
        return "Insert".into();
    }
    let n = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .and_then(|s| u32::from_str_radix(s, 16).ok())
        .or_else(|| trimmed.parse().ok());
    match n {
        Some(0x08) => "Backspace".into(),
        Some(0x09) => "Tab".into(),
        Some(0x0d) => "Enter".into(),
        Some(0x1b) => "Esc".into(),
        Some(0x20) => "Space".into(),
        Some(0x21) => "Page Up".into(),
        Some(0x22) => "Page Down".into(),
        Some(0x23) => "End".into(),
        Some(0x24) => "Home".into(),
        Some(0x25) => "Left".into(),
        Some(0x26) => "Up".into(),
        Some(0x27) => "Right".into(),
        Some(0x28) => "Down".into(),
        Some(0x2d) => "Insert".into(),
        Some(0x2e) => "Delete".into(),
        Some(n @ 0x60..=0x69) => format!("Num {}", n - 0x60),
        Some(0x6a) => "Num *".into(),
        Some(0x6b) => "Num +".into(),
        Some(0x6d) => "Num -".into(),
        Some(0x6e) => "Num .".into(),
        Some(0x6f) => "Num /".into(),
        Some(n @ 0x70..=0x87) => format!("F{}", n - 0x6f),
        Some(n @ 0x30..=0x39) | Some(n @ 0x41..=0x5a) => char::from_u32(n).unwrap().to_string(),
        _ => trimmed.into(),
    }
}
