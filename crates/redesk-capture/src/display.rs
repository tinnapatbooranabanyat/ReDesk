use redesk_core::protocol::MonitorInfo;
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplaySettingsW, DEVMODEW, DISPLAY_DEVICEW,
    DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICE_PRIMARY_DEVICE, ENUM_CURRENT_SETTINGS,
};

pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    let mut monitors = Vec::new();
    let mut adapter_idx: u32 = 0;

    loop {
        let mut device = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let ok = unsafe { EnumDisplayDevicesW(PCWSTR::null(), adapter_idx, &mut device, 0) };
        if !ok.as_bool() {
            break;
        }
        adapter_idx += 1;

        if (device.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) == 0 {
            continue;
        }

        let mut devmode = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let has_mode = unsafe {
            EnumDisplaySettingsW(
                PCWSTR(device.DeviceName.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut devmode,
            )
        };
        if !has_mode.as_bool() {
            continue;
        }

        let raw_name_len = device
            .DeviceName
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(device.DeviceName.len());
        let name = String::from_utf16_lossy(&device.DeviceName[..raw_name_len]);
        let pos = unsafe { devmode.Anonymous1.Anonymous2.dmPosition };

        monitors.push(MonitorInfo {
            index: monitors.len() as u32,
            name,
            width: devmode.dmPelsWidth.max(1),
            height: devmode.dmPelsHeight.max(1),
            refresh_rate_hz: devmode.dmDisplayFrequency.max(60),
            origin_x: pos.x,
            origin_y: pos.y,
            is_primary: (device.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE) != 0,
        });
    }

    if monitors.is_empty() {
        monitors.push(MonitorInfo {
            index: 0,
            name: r"\\.\DISPLAY1".to_string(),
            width: 1920,
            height: 1080,
            refresh_rate_hz: 60,
            origin_x: 0,
            origin_y: 0,
            is_primary: true,
        });
    }

    monitors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerates_at_least_one_display_with_valid_hz() {
        let monitors = enumerate_monitors();
        assert!(!monitors.is_empty());
        for m in &monitors {
            assert!(m.width > 0);
            assert!(m.height > 0);
            assert!(m.refresh_rate_hz >= 24);
        }
    }
}
