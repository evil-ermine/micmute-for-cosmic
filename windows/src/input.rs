// SPDX-License-Identifier: GPL-3.0-or-later
//! Key state is polled rather than hooked: a hook would see every keystroke,
//! slow down input, and could miss a release and leave the microphone open.
use crate::keys;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub struct Shortcut(Vec<Vec<i32>>);

impl Shortcut {
    pub fn new(tokens: &[String]) -> Self {
        let codes = |t: &String| keys::codes(t).into_iter().map(i32::from).collect();
        Self(tokens.iter().map(codes).collect())
    }

    /// Whether any and all of the shortcut's keys are pressed.
    pub fn pressed(&self) -> (bool, bool) {
        let count = self.0.iter().filter(|codes| {
            // Bit 0 catches a tap that began and ended between two polls. Query
            // every code so that no stale tap is reported later.
            codes.iter().fold(false, |down, code| down | (unsafe { GetAsyncKeyState(*code) } != 0))
        });
        let count = count.count();
        (count > 0, count > 0 && count == self.0.len())
    }
}

fn down() -> Vec<u16> {
    // The left and right mouse buttons are needed to use the window itself.
    (3..0xFF).filter(|code| unsafe { GetAsyncKeyState(i32::from(*code)) } < 0).collect()
}

/// `Ok(None)` means that the user cancelled with Esc or the button.
pub fn capture(
    cancel: &Arc<AtomicBool>,
    mut keep_alive: impl FnMut(),
) -> Result<Option<Vec<String>>, &'static str> {
    let end = Instant::now() + Duration::from_secs(15);
    let mut ignored = down();
    let mut best: Vec<String> = vec![];
    let mut released = None;
    while Instant::now() < end {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        keep_alive();
        let now = down();
        ignored.retain(|code| now.contains(code));
        let mut pressed: Vec<String> =
            now.iter().filter(|code| !ignored.contains(code)).filter_map(|c| keys::token(*c)).collect();
        keys::sort(&mut pressed);
        if pressed == ["KEY_ESC"] {
            return Ok(None);
        }
        if !pressed.is_empty() {
            released = None;
            if pressed.len() >= best.len() {
                best = pressed;
            }
        } else if !best.is_empty()
            && released.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(150)
        {
            let mouse = best.iter().any(|k| k.starts_with("BTN_"));
            let valid = best.len() <= 8 && !(mouse && best.len() > 1);
            return if valid { Ok(Some(best)) } else { Err("shortcut_invalid") };
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err("capture_timeout")
}

pub fn label(tokens: &[String]) -> String {
    keys::label(tokens, |code| unsafe {
        let mut scan = MapVirtualKeyW(code.into(), MAPVK_VK_TO_VSC_EX);
        if scan == 0 {
            return None;
        }
        // Keys that share a scan code with the numeric keypad.
        if matches!(code, 0x21..=0x2E | 0x5D | 0x6F | 0x90) {
            scan |= 0xE000;
        }
        let extended = if scan & 0xE000 == 0xE000 { 1 << 24 } else { 0 };
        let mut buffer = [0u16; 64];
        let length = GetKeyNameTextW((((scan & 0xFF) << 16) | extended) as i32, &mut buffer);
        (length > 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
    })
}
