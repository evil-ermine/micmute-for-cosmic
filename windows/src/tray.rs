// SPDX-License-Identifier: GPL-3.0-or-later
//! The background process: notification-area icon, menu and engine. The
//! settings window is a separate process that talks to it with messages.
use crate::config::Settings;
use crate::engine::{Command, Engine, State};
use crate::i18n::Translator;
use crate::{input, sound, system};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

const CLASS: PCWSTR = w!("org.micmuteforcosmic.MicMute.Tray");
const ICON_EVENT: u32 = WM_APP + 1;
const STATE_CHANGED: u32 = WM_APP + 2;
const QUERY: u32 = WM_APP + 3;
const REQUEST: u32 = WM_APP + 4;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Start = 1,
    Stop,
    Reload,
    Capturing,
    Quit,
}

fn find() -> Option<HWND> {
    unsafe { FindWindowW(CLASS, None) }.ok().filter(|window| !window.is_invalid())
}

pub fn send(request: Request) -> bool {
    find().is_some_and(|window| unsafe {
        PostMessageW(Some(window), REQUEST, WPARAM(request as usize), LPARAM(0)).is_ok()
    })
}

/// `None` when the background process is not running.
pub fn query() -> Option<State> {
    let mut code = 0;
    unsafe {
        SendMessageTimeoutW(
            find()?,
            QUERY,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            500,
            Some(&mut code),
        );
    }
    State::from_code(code)
}

/// Starts the background process if needed and waits until it answers.
pub fn ensure() -> bool {
    if query().is_some() {
        return true;
    }
    if !system::spawn_self(&["--background"]) {
        return false;
    }
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if query().is_some() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// False if another process already holds `name` in this session.
pub fn only_instance(name: PCWSTR) -> bool {
    unsafe {
        // The handle is kept open until the process ends.
        CreateMutexW(None, false, name).is_ok() && GetLastError() != ERROR_ALREADY_EXISTS
    }
}

struct Tray {
    engine: Engine,
    values: Settings,
    t: Translator,
    state: State,
    taskbar_created: u32,
}

thread_local! {
    // Handlers never keep this borrowed across a call that dispatches messages.
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Tray) -> R) -> Option<R> {
    TRAY.with(|tray| tray.try_borrow_mut().ok()?.as_mut().map(f))
}

fn translator(values: &Settings) -> Translator {
    Translator::new(&values.language, &system::locale())
}

impl Tray {
    fn reload(&mut self) {
        // An invalid file is reported by the window; the last valid settings stay.
        if let Ok(values) = Settings::load() {
            self.t = translator(&values);
            self.values = values.clone();
            self.engine.send(Command::Settings(Box::new(values)));
        }
    }

    fn icon(&self, window: HWND) -> NOTIFYICONDATAW {
        let resource = match self.state {
            State::Stopped => 4,
            State::Open => 3,
            State::AudioUnavailable => 5,
            State::Muted | State::Capture => 2,
        };
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: ICON_EVENT,
            ..Default::default()
        };
        let shortcut = if self.values.ready() {
            input::label(&self.values.shortcut)
        } else {
            self.t.t("not_set").to_owned()
        };
        let tip = format!("MicMute · {}\n{shortcut}", self.t.t(self.state.key()));
        let room = data.szTip.len() - 1;
        for (target, unit) in data.szTip[..room].iter_mut().zip(tip.encode_utf16()) {
            *target = unit;
        }
        unsafe {
            // LR_SHARED icons are cached by Windows and are not destroyed here.
            data.hIcon = GetModuleHandleW(None)
                .and_then(|module| {
                    LoadImageW(
                        Some(module.into()),
                        PCWSTR(resource as *const u16),
                        IMAGE_ICON,
                        GetSystemMetrics(SM_CXSMICON),
                        GetSystemMetrics(SM_CYSMICON),
                        LR_SHARED,
                    )
                })
                .map(|handle| HICON(handle.0))
                .unwrap_or_default();
        }
        data
    }
}

fn show_icon(window: HWND) {
    if let Some(icon) = with(|tray| tray.icon(window)) {
        unsafe {
            // Adding fails if the icon is there; modifying fails if it is not.
            if !Shell_NotifyIconW(NIM_MODIFY, &icon).as_bool() {
                let _ = Shell_NotifyIconW(NIM_ADD, &icon);
            }
        }
    }
}

fn menu(window: HWND) -> Result<()> {
    let Some(entries) = with(|tray| {
        let toggle = if tray.state == State::Stopped { "start" } else { "stop" };
        ["settings", toggle, "restart", "test", "about", "quit"]
            .map(|key| (key, HSTRING::from(tray.t.t(key))))
    }) else {
        return Ok(());
    };
    let chosen = unsafe {
        let menu = CreatePopupMenu()?;
        for (index, (key, text)) in entries.iter().enumerate() {
            if *key == "quit" {
                AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
            }
            AppendMenuW(menu, MF_STRING, index + 1, text)?;
        }
        SetMenuDefaultItem(menu, 1, 0)?;
        let mut point = POINT::default();
        GetCursorPos(&mut point)?;
        // Without the foreground, the menu would stay open after a click elsewhere.
        let _ = SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, flags, point.x, point.y, None, window, None);
        let _ = DestroyMenu(menu);
        chosen.0 as usize
    };
    let Some((key, _)) = chosen.checked_sub(1).and_then(|index| entries.get(index)) else {
        return Ok(());
    };
    match *key {
        "settings" => {
            system::spawn_self(&["--settings"]);
        }
        "about" => {
            system::spawn_self(&["--about"]);
        }
        "start" => handle(window, Request::Start as usize),
        "stop" => handle(window, Request::Stop as usize),
        "restart" => {
            handle(window, Request::Stop as usize);
            handle(window, Request::Start as usize);
        }
        "test" => {
            with(|tray| {
                let values = tray.values.clone();
                std::thread::spawn(move || sound::play(&values, true));
            });
        }
        _ => handle(window, Request::Quit as usize),
    }
    Ok(())
}

fn handle(window: HWND, request: usize) {
    if request == Request::Quit as usize {
        unsafe {
            let _ = DestroyWindow(window);
        }
        return;
    }
    let needs_setup = with(|tray| {
        if request == Request::Start as usize {
            if !tray.values.ready() {
                return true;
            }
            tray.engine.send(Command::Start);
        } else if request == Request::Stop as usize {
            tray.engine.send(Command::Stop);
        } else if request == Request::Capturing as usize {
            tray.engine.send(Command::Capturing);
        } else if request == Request::Reload as usize {
            tray.reload();
        }
        false
    });
    if needs_setup == Some(true) {
        system::spawn_self(&["--settings"]);
    }
    if request == Request::Reload as usize {
        show_icon(window);
    }
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        ICON_EVENT => match lparam.0 as u32 {
            WM_LBUTTONUP => {
                system::spawn_self(&["--settings"]);
            }
            WM_RBUTTONUP => {
                let _ = menu(window);
            }
            _ => {}
        },
        STATE_CHANGED => {
            if let Some(state) = State::from_code(wparam.0) {
                with(|tray| tray.state = state);
                show_icon(window);
            }
        }
        QUERY => return LRESULT(with(|tray| tray.state as isize).unwrap_or(0)),
        REQUEST => handle(window, wparam.0),
        // Signing out ends the process soon after this message returns.
        WM_ENDSESSION if wparam.0 != 0 => {
            with(|tray| tray.engine.quit());
        }
        WM_DESTROY => unsafe {
            if let Some(icon) = with(|tray| tray.icon(window)) {
                let _ = Shell_NotifyIconW(NIM_DELETE, &icon);
            }
            with(|tray| tray.engine.quit());
            PostQuitMessage(0);
        },
        _ => {
            // Explorer restarted and lost every icon.
            if with(|tray| tray.taskbar_created == message) == Some(true) {
                show_icon(window);
            }
            return unsafe { DefWindowProcW(window, message, wparam, lparam) };
        }
    }
    LRESULT(0)
}

pub fn run() -> Result<()> {
    if !only_instance(w!("Local\\MicMute.Tray")) {
        return Ok(());
    }
    system::allow_dark_menus();
    let values = Settings::load().unwrap_or_default();
    unsafe {
        let module = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: module.into(),
            lpszClassName: CLASS,
            ..Default::default()
        });
        // Not a message-only window: those miss the taskbar and sign-out messages.
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CLASS,
            w!("MicMute"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        )?;
        let target = window.0 as isize;
        let engine = Engine::start(values.clone(), move |state| {
            let window = HWND(target as *mut _);
            let _ = PostMessageW(Some(window), STATE_CHANGED, WPARAM(state as usize), LPARAM(0));
        });
        if values.autostart && values.ready() {
            engine.send(Command::Start);
        }
        let tray = Tray {
            engine,
            t: translator(&values),
            values,
            state: State::Stopped,
            taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
        };
        TRAY.with(|slot| *slot.borrow_mut() = Some(tray));
        show_icon(window);

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    Ok(())
}
