// SPDX-License-Identifier: GPL-3.0-or-later
use std::process::Command;
use windows::Win32::Globalization::GetUserDefaultLocaleName;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCSTR, PCWSTR, w};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

pub fn locale() -> String {
    let mut buffer = [0u16; 85];
    let length = unsafe { GetUserDefaultLocaleName(&mut buffer) };
    String::from_utf16_lossy(&buffer[..(length.max(1) - 1) as usize])
}

pub fn autostart(enabled: bool) -> Result<(), &'static str> {
    unsafe {
        if !enabled {
            // Absent already is what was asked for.
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("MicMute"));
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|_| "save_failed")?;
        let command: Vec<u16> =
            format!("\"{}\" --background\0", exe.display()).encode_utf16().collect();
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN,
            w!("MicMute"),
            REG_SZ.0,
            Some(command.as_ptr().cast()),
            (command.len() * 2) as u32,
        )
        .ok()
        .map_err(|_| "save_failed")
    }
}

/// The accent colour chosen in Windows settings, as red, green, blue.
pub fn accent() -> Option<[u8; 3]> {
    let mut value = 0u32;
    let mut size = 4;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\DWM"),
            w!("AccentColor"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
        .ok()
        .ok()?;
    }
    let [red, green, blue, _] = value.to_le_bytes();
    Some([red, green, blue])
}

/// Lets the notification-area menu follow the dark theme. Windows has no public
/// function for this; the export is stable since 1809 and is skipped if missing.
pub fn allow_dark_menus() {
    const SET_PREFERRED_APP_MODE: usize = 135;
    const ALLOW_DARK: i32 = 1;
    unsafe {
        let Ok(library) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else {
            return;
        };
        if let Some(function) = GetProcAddress(library, PCSTR(SET_PREFERRED_APP_MODE as *const u8)) {
            let set_mode: extern "system" fn(i32) -> i32 = std::mem::transmute(function);
            set_mode(ALLOW_DARK);
        }
    }
}

pub fn open_link(url: &str) -> bool {
    let result =
        unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
    result.0 as usize > 32
}

pub fn spawn_self(arguments: &[&str]) -> bool {
    std::env::current_exe().and_then(|exe| Command::new(exe).args(arguments).spawn()).is_ok()
}
