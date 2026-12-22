// SPDX-License-Identifier: GPL-3.0-or-later
//! Shortcut tokens. Common keys use the same names as the COSMIC version;
//! anything else is stored as its virtual-key code, such as `VK_BA`.

const MODIFIERS: [(&str, &str, [u16; 2]); 4] = [
    ("CTRL", "Ctrl", [0xA2, 0xA3]),
    ("ALT", "Alt", [0xA4, 0xA5]),
    ("SHIFT", "Shift", [0xA0, 0xA1]),
    ("SUPER", "Win", [0x5B, 0x5C]),
];
const NAMED: [(&str, &str, u16); 19] = [
    ("BTN_LEFT", "Mouse 1", 0x01),
    ("BTN_RIGHT", "Mouse 2", 0x02),
    ("BTN_MIDDLE", "Mouse 3", 0x04),
    ("BTN_SIDE", "Mouse 4", 0x05),
    ("BTN_EXTRA", "Mouse 5", 0x06),
    ("KEY_BACKSPACE", "Backspace", 0x08),
    ("KEY_TAB", "Tab", 0x09),
    ("KEY_ENTER", "Enter", 0x0D),
    ("KEY_PAUSE", "Pause", 0x13),
    ("KEY_CAPSLOCK", "Caps Lock", 0x14),
    ("KEY_ESC", "Esc", 0x1B),
    ("KEY_SPACE", "Space", 0x20),
    ("KEY_PAGEUP", "Page Up", 0x21),
    ("KEY_PAGEDOWN", "Page Down", 0x22),
    ("KEY_END", "End", 0x23),
    ("KEY_HOME", "Home", 0x24),
    ("KEY_INSERT", "Insert", 0x2D),
    ("KEY_DELETE", "Delete", 0x2E),
    ("KEY_SCROLLLOCK", "Scroll Lock", 0x91),
];

/// The token for a virtual-key code, or `None` for codes that are not a
/// distinct key. The side-neutral Shift, Ctrl and Alt codes duplicate 0xA0-0xA5.
pub fn token(code: u16) -> Option<String> {
    if let Some((name, ..)) = MODIFIERS.iter().find(|(.., codes)| codes.contains(&code)) {
        return Some((*name).into());
    }
    if let Some((name, ..)) = NAMED.iter().find(|(.., vk)| *vk == code) {
        return Some((*name).into());
    }
    match code {
        0x10..=0x12 | 0x00 | 0xE5 | 0xE7 | 0xFF.. => None,
        0x30..=0x39 | 0x41..=0x5A => Some(format!("KEY_{}", code as u8 as char)),
        0x70..=0x87 => Some(format!("KEY_F{}", code - 0x6F)),
        _ => Some(format!("VK_{code:02X}")),
    }
}

/// Virtual-key codes that satisfy a token; empty when the token is unknown.
pub fn codes(name: &str) -> Vec<u16> {
    if let Some((.., codes)) = MODIFIERS.iter().find(|(n, ..)| *n == name) {
        return codes.to_vec();
    }
    (1..0xFF).filter(|code| token(*code).as_deref() == Some(name)).collect()
}

pub fn sort(tokens: &mut Vec<String>) {
    tokens.sort_by_key(|t| {
        let rank = MODIFIERS.iter().position(|(name, ..)| name == t);
        (rank.unwrap_or(MODIFIERS.len()), t.clone())
    });
    tokens.dedup();
}

/// `describe` names layout-dependent keys, such as Ç on a Brazilian keyboard.
pub fn label(tokens: &[String], describe: impl Fn(u16) -> Option<String>) -> String {
    let one = |token: &String| {
        if let Some((_, text, _)) = MODIFIERS.iter().find(|(name, ..)| name == token) {
            return (*text).to_owned();
        }
        if let Some((_, text, _)) = NAMED.iter().find(|(name, ..)| name == token) {
            return (*text).to_owned();
        }
        if let Some(text) = token.strip_prefix("KEY_") {
            return text.to_owned();
        }
        let code = codes(token).first().copied();
        code.and_then(&describe).unwrap_or_else(|| token.clone())
    };
    tokens.iter().map(one).collect::<Vec<_>>().join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_roundtrip() {
        for code in 1..0xFF {
            if let Some(name) = token(code) {
                assert!(codes(&name).contains(&code), "{name}");
            }
        }
        assert_eq!(token(0x41).unwrap(), "KEY_A");
        assert_eq!(token(0x87).unwrap(), "KEY_F24");
        assert_eq!(token(0xA3).unwrap(), "CTRL");
        assert_eq!(token(0x11), None);
        assert!(codes("KEY_NOPE").is_empty());
    }

    #[test]
    fn order_and_labels() {
        let mut keys: Vec<String> = ["VK_BA", "SHIFT", "CTRL", "SHIFT"].map(Into::into).into();
        sort(&mut keys);
        assert_eq!(keys, ["CTRL", "SHIFT", "VK_BA"]);
        assert_eq!(label(&keys, |_| Some("Ç".into())), "Ctrl + Shift + Ç");
        assert_eq!(label(&keys, |_| None), "Ctrl + Shift + VK_BA");
    }
}
