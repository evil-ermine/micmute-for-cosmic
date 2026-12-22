// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod config;
mod control;
mod i18n;
mod keys;

#[cfg(windows)]
mod apps;
#[cfg(windows)]
mod audio;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod input;
#[cfg(windows)]
mod sound;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod ui;

#[cfg(not(windows))]
fn main() {
    eprintln!("This program only runs on Windows. The COSMIC version is in the parent folder.");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() {
    use std::process::exit;
    use tray::Request;

    let argument = std::env::args().nth(1);
    match argument.as_deref() {
        None => {
            // The window still opens, and shows the problem, if this fails.
            tray::ensure();
            settings(false);
        }
        Some("--settings") => settings(false),
        Some("--about") => settings(true),
        Some("--background") => exit(i32::from(tray::run().is_err())),
        Some("--start") => exit(i32::from(!(tray::ensure() && tray::send(Request::Start)))),
        Some("--stop") => exit(i32::from(!tray::send(Request::Stop))),
        Some("--quit") => exit(i32::from(!tray::send(Request::Quit))),
        Some("--diagnose") => diagnose(),
        Some(_) => exit(2),
    }
}

#[cfg(windows)]
fn settings(about: bool) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{HSTRING, w};
    if !tray::only_instance(w!("Local\\MicMute.Settings")) {
        unsafe {
            if let Ok(window) = FindWindowW(None, &HSTRING::from(ui::TITLE)) {
                if IsIconic(window).as_bool() {
                    let _ = ShowWindow(window, SW_RESTORE);
                }
                let _ = SetForegroundWindow(window);
            }
        }
        return;
    }
    // Without a console, a failure would otherwise just make the window vanish.
    let show = |text: String| unsafe {
        eprintln!("{text}");
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(ui::TITLE), MB_ICONERROR);
    };
    std::panic::set_hook(Box::new(move |panic| show(panic.to_string())));
    if let Err(error) = ui::run(about) {
        show(error.to_string());
        std::process::exit(1);
    }
}

/// Visible when the output is redirected, as in `MicMute.exe --diagnose | more`.
#[cfg(windows)]
fn diagnose() {
    use control::Backend;
    println!("MicMute {}", env!("CARGO_PKG_VERSION"));
    println!("state: {:?}", tray::query());
    match audio::Wasapi::new().and_then(|mut audio| audio.streams()) {
        Ok(streams) => {
            println!("capture sessions: {}", streams.len());
            for stream in streams {
                println!("{:?} mute={} active={}", stream.exe, stream.mute, stream.active);
                println!("    {}", stream.id);
            }
        }
        Err(_) => println!("audio service unavailable"),
    }
}
