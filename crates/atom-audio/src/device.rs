use cpal::Device;
use cpal::traits::{DeviceTrait, HostTrait};

/// Cross-platform OS audio device enumeration via `cpal` (WASAPI / CoreAudio / PipeWire / ALSA).
pub struct AudioDeviceManager;

impl AudioDeviceManager {
    pub fn list_input_devices() -> Vec<String> {
        let host = cpal::default_host();
        let Ok(devices) = host.input_devices() else {
            return Vec::new();
        };
        devices.filter_map(|d| d.name().ok()).collect()
    }

    pub fn list_output_devices() -> Vec<String> {
        let host = cpal::default_host();
        let Ok(devices) = host.output_devices() else {
            return Vec::new();
        };
        devices.filter_map(|d| d.name().ok()).collect()
    }

    pub fn input_device_by_index(index: Option<usize>) -> Option<Device> {
        let host = cpal::default_host();
        match index {
            None => host.default_input_device(),
            Some(i) => host.input_devices().ok()?.nth(i),
        }
    }

    pub fn output_device_by_index(index: Option<usize>) -> Option<Device> {
        let host = cpal::default_host();
        match index {
            None => host.default_output_device(),
            Some(i) => host.output_devices().ok()?.nth(i),
        }
    }
}
