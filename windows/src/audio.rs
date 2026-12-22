// SPDX-License-Identifier: GPL-3.0-or-later
//! Capture sessions through WASAPI. Hardware microphones are never muted.
use crate::control::{AudioError, Backend, Stream};
use std::ffi::c_void;
use std::path::Path;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::core::{Interface, PCWSTR, PWSTR, Result, w};

impl From<windows::core::Error> for AudioError {
    fn from(_: windows::core::Error) -> Self {
        Self
    }
}

/// Must be created and used on one thread.
pub struct Wasapi {
    devices: IMMDeviceEnumerator,
    volumes: Vec<ISimpleAudioVolume>,
}

impl Wasapi {
    pub fn new() -> std::result::Result<Self, AudioError> {
        unsafe {
            // Already initialized on this thread is fine; it stays until exit.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            Ok(Self {
                devices: CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?,
                volumes: vec![],
            })
        }
    }

    fn device_streams(&mut self, device: &IMMDevice, streams: &mut Vec<Stream>) -> Result<()> {
        unsafe {
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for index in 0..sessions.GetCount()? {
                // Sessions can vanish while they are listed; skip only that one.
                let read = || -> Result<_> {
                    let control = sessions.GetSession(index)?;
                    let volume: ISimpleAudioVolume = control.cast()?;
                    let info: IAudioSessionControl2 = control.cast()?;
                    let id = take_string(info.GetSessionIdentifier()?);
                    let exe = process_path(info.GetProcessId().unwrap_or(0))
                        .map(|path| file_name(&path))
                        .unwrap_or_else(|| exe_from_id(&id));
                    let stream = Stream {
                        mute: volume.GetMute()?.as_bool(),
                        active: control.GetState()? == AudioSessionStateActive,
                        id,
                        exe,
                    };
                    Ok((stream, volume))
                };
                if let Ok((stream, volume)) = read() {
                    streams.push(stream);
                    self.volumes.push(volume);
                }
            }
        }
        Ok(())
    }
}

impl Backend for Wasapi {
    fn streams(&mut self) -> std::result::Result<Vec<Stream>, AudioError> {
        self.volumes.clear();
        let mut streams = vec![];
        unsafe {
            let devices = self.devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            for index in 0..devices.GetCount()? {
                if let Ok(device) = devices.Item(index) {
                    // A device being unplugged must not hide the others.
                    let _ = self.device_streams(&device, &mut streams);
                }
            }
        }
        Ok(streams)
    }

    fn set_mute(&mut self, index: usize, mute: bool) -> std::result::Result<(), AudioError> {
        let volume = self.volumes.get(index).ok_or(AudioError)?;
        unsafe { volume.SetMute(mute, std::ptr::null())? };
        Ok(())
    }
}

unsafe fn take_string(text: PWSTR) -> String {
    unsafe {
        let result = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0 as *const c_void));
        result
    }
}

/// Session identifiers look like `{device}|\Device\...\app.exe%b{guid}`. This
/// names programs that cannot be opened, such as those run as administrator.
fn exe_from_id(id: &str) -> String {
    let path = id.split_once('|').map_or("", |(_, rest)| rest);
    let path = path.split("%b").next().unwrap_or("");
    if path.to_lowercase().ends_with(".exe") { file_name(path) } else { String::new() }
}

pub fn file_name(path: &str) -> String {
    path.rsplit('\\').next().unwrap_or("").to_owned()
}

pub fn process_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let result =
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut size);
        let _ = CloseHandle(process);
        result.ok()?;
        Some(String::from_utf16_lossy(&buffer[..size as usize]))
    }
}

/// The product description shown by Task Manager, or the file name.
pub fn display_name(path: &str) -> String {
    let fallback = || {
        let stem = Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned());
        stem.unwrap_or_else(|| path.to_owned())
    };
    description(path).filter(|name| !name.is_empty()).unwrap_or_else(fallback)
}

fn description(path: &str) -> Option<String> {
    let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let path = PCWSTR(path.as_ptr());
    unsafe {
        let size = GetFileVersionInfoSizeW(path, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(path, None, size, data.as_mut_ptr().cast()).ok()?;
        let query = |key: PCWSTR| {
            let mut value = std::ptr::null_mut::<c_void>();
            let mut length = 0;
            VerQueryValueW(data.as_ptr().cast(), key, &mut value, &mut length)
                .as_bool()
                .then_some((value, length as usize))
                .filter(|(value, length)| !value.is_null() && *length > 0)
        };
        let (translation, bytes) = query(w!("\\VarFileInfo\\Translation"))?;
        if bytes < 4 {
            return None;
        }
        let language = translation.cast::<u16>().read_unaligned();
        let codepage = translation.cast::<u16>().add(1).read_unaligned();
        let key: Vec<u16> =
            format!("\\StringFileInfo\\{language:04x}{codepage:04x}\\FileDescription\0")
                .encode_utf16()
                .collect();
        let (text, _) = query(PCWSTR(key.as_ptr()))?;
        Some(PCWSTR(text.cast()).to_string().ok()?.trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exe_from_session_identifier() {
        let id = r"{0.0.1.00000000}.{aa}|\Device\HarddiskVolume3\Apps\Discord.exe%b{00000000-0000}";
        assert_eq!(exe_from_id(id), "Discord.exe");
        assert_eq!(exe_from_id("{0.0.1}|#%b{00}"), "");
        assert_eq!(exe_from_id(""), "");
    }
}
