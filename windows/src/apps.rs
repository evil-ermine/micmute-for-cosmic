// SPDX-License-Identifier: GPL-3.0-or-later
use crate::audio::{Wasapi, display_name, file_name, process_path};
use crate::config::App;
use crate::control::{AudioError, Backend};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

#[derive(Clone, Debug)]
pub struct Found {
    pub app: App,
    pub active: bool,
}

const HIDDEN: [&str; 6] = [
    "explorer.exe",
    "applicationframehost.exe",
    "textinputhost.exe",
    "shellexperiencehost.exe",
    "searchhost.exe",
    "startmenuexperiencehost.exe",
];

unsafe extern "system" fn collect(window: HWND, data: LPARAM) -> BOOL {
    unsafe {
        let pids = &mut *(data.0 as *mut Vec<u32>);
        if IsWindowVisible(window).as_bool() && GetWindowTextLengthW(window) > 0 {
            let mut pid = 0;
            GetWindowThreadProcessId(window, Some(&mut pid));
            if !pids.contains(&pid) {
                pids.push(pid);
            }
        }
        true.into()
    }
}

/// Saved apps, apps with a capture session, then other programs with a window.
pub fn discover(saved: &[App]) -> Result<Vec<Found>, AudioError> {
    let streams = Wasapi::new()?.streams()?;
    let mut pids: Vec<u32> = vec![];
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&raw mut pids as isize));
    }
    let running: Vec<App> = pids
        .into_iter()
        .filter(|pid| *pid != std::process::id())
        .filter_map(process_path)
        .map(|path| App { name: display_name(&path), value: file_name(&path) })
        .filter(|app| !HIDDEN.iter().any(|exe| app.is(exe)))
        .collect();

    let mut found: Vec<Found> =
        saved.iter().map(|app| Found { app: app.clone(), active: false }).collect();
    for stream in streams.iter().filter(|s| !s.exe.is_empty()) {
        match found.iter_mut().find(|f| f.app.is(&stream.exe)) {
            Some(known) => known.active |= stream.active,
            None => {
                let name = running.iter().find(|a| a.is(&stream.exe)).map(|a| a.name.clone());
                let name = name.unwrap_or_else(|| stream.exe.trim_end_matches(".exe").to_owned());
                let app = App { value: stream.exe.clone(), name };
                found.push(Found { app, active: stream.active });
            }
        }
    }
    for app in running {
        if !found.iter().any(|f| f.app.is(&app.value)) {
            found.push(Found { app, active: false });
        }
    }
    found.sort_by_key(|f| {
        (!saved.iter().any(|a| a.is(&f.app.value)), !f.active, f.app.name.to_lowercase())
    });
    Ok(found)
}
