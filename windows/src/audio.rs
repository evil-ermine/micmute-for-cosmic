// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows shares one mute state between all apps that record from the same
//! microphone, and setting it for one app's session changes every other app.
//! MicMute therefore mutes the microphones themselves.
use crate::control::{AudioError, Backend, Microphone};
use std::ffi::c_void;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::{PWSTR, Result};

impl From<windows::core::Error> for AudioError {
    fn from(_: windows::core::Error) -> Self {
        Self
    }
}

/// Must be created and used on one thread.
pub struct Wasapi {
    devices: IMMDeviceEnumerator,
    volumes: Vec<IAudioEndpointVolume>,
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
}

fn open(device: &IMMDevice) -> Result<(Microphone, IAudioEndpointVolume)> {
    unsafe {
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        let mute = volume.GetMute()?.as_bool();
        Ok((Microphone { id: take_string(device.GetId()?), mute }, volume))
    }
}

impl Backend for Wasapi {
    fn microphones(&mut self) -> std::result::Result<Vec<Microphone>, AudioError> {
        self.volumes.clear();
        let mut microphones = vec![];
        unsafe {
            let devices = self.devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            for index in 0..devices.GetCount()? {
                // A device being unplugged must not hide the others.
                if let Ok((microphone, volume)) = devices.Item(index).and_then(|d| open(&d)) {
                    microphones.push(microphone);
                    self.volumes.push(volume);
                }
            }
        }
        Ok(microphones)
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
