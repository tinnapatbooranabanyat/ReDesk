use redesk_core::permissions::{PermissionGuard, PermissionTier};
use redesk_core::protocol::{InputEvent, MonitorInfo, MouseButton};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
    VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

use crate::dxgi::CaptureError;

pub fn normalize_virtual_desktop_coords(
    norm_x: f64,
    norm_y: f64,
    monitor: &MonitorInfo,
    virt_x: i32,
    virt_y: i32,
    virt_w: i32,
    virt_h: i32,
) -> (i32, i32) {
    let clamped_x = norm_x.clamp(0.0, 1.0);
    let clamped_y = norm_y.clamp(0.0, 1.0);
    let abs_px_x = monitor.origin_x as f64 + clamped_x * (monitor.width.saturating_sub(1)) as f64;
    let abs_px_y = monitor.origin_y as f64 + clamped_y * (monitor.height.saturating_sub(1)) as f64;

    let vx = (((abs_px_x - virt_x as f64) * 65535.0) / (virt_w.max(1) - 1).max(1) as f64).round();
    let vy = (((abs_px_y - virt_y as f64) * 65535.0) / (virt_h.max(1) - 1).max(1) as f64).round();
    (vx.clamp(0.0, 65535.0) as i32, vy.clamp(0.0, 65535.0) as i32)
}

pub struct InputInjector;

impl InputInjector {
    pub fn inject(
        event: &InputEvent,
        monitor: &MonitorInfo,
        permission: PermissionTier,
    ) -> Result<(), CaptureError> {
        PermissionGuard::check_input(permission)
            .map_err(|e| CaptureError::PermissionDenied(e.to_string()))?;

        let input = match event {
            InputEvent::MouseMove { x, y } => {
                let (vx, vy, vw, vh) = unsafe {
                    (
                        GetSystemMetrics(SM_XVIRTUALSCREEN),
                        GetSystemMetrics(SM_YVIRTUALSCREEN),
                        GetSystemMetrics(SM_CXVIRTUALSCREEN),
                        GetSystemMetrics(SM_CYVIRTUALSCREEN),
                    )
                };
                let (dx, dy) = normalize_virtual_desktop_coords(*x, *y, monitor, vx, vy, vw, vh);
                INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dx,
                            dy,
                            mouseData: 0,
                            dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                }
            }
            InputEvent::MouseButton { button, pressed } => {
                let (flags, mouse_data) = match (button, pressed) {
                    (MouseButton::Left, true) => (MOUSEEVENTF_LEFTDOWN, 0),
                    (MouseButton::Left, false) => (MOUSEEVENTF_LEFTUP, 0),
                    (MouseButton::Right, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
                    (MouseButton::Right, false) => (MOUSEEVENTF_RIGHTUP, 0),
                    (MouseButton::Middle, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
                    (MouseButton::Middle, false) => (MOUSEEVENTF_MIDDLEUP, 0),
                    (MouseButton::X1, true) => (MOUSEEVENTF_XDOWN, 1),
                    (MouseButton::X1, false) => (MOUSEEVENTF_XUP, 1),
                    (MouseButton::X2, true) => (MOUSEEVENTF_XDOWN, 2),
                    (MouseButton::X2, false) => (MOUSEEVENTF_XUP, 2),
                };
                INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dx: 0,
                            dy: 0,
                            mouseData: mouse_data,
                            dwFlags: flags,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                }
            }
            InputEvent::MouseWheel { delta_x, delta_y } => {
                if *delta_y != 0 {
                    INPUT {
                        r#type: INPUT_MOUSE,
                        Anonymous: INPUT_0 {
                            mi: MOUSEINPUT {
                                dx: 0,
                                dy: 0,
                                mouseData: *delta_y as u32,
                                dwFlags: MOUSEEVENTF_WHEEL,
                                time: 0,
                                dwExtraInfo: 0,
                            },
                        },
                    }
                } else {
                    INPUT {
                        r#type: INPUT_MOUSE,
                        Anonymous: INPUT_0 {
                            mi: MOUSEINPUT {
                                dx: 0,
                                dy: 0,
                                mouseData: *delta_x as u32,
                                dwFlags: MOUSEEVENTF_HWHEEL,
                                time: 0,
                                dwExtraInfo: 0,
                            },
                        },
                    }
                }
            }
            InputEvent::Key {
                virtual_key,
                scan_code,
                pressed,
                extended,
            } => {
                let resolved_scan = if *scan_code != 0 {
                    *scan_code
                } else {
                    unsafe { MapVirtualKeyW(*virtual_key as u32, MAPVK_VK_TO_VSC) as u16 }
                };
                let mut flags = KEYEVENTF_SCANCODE;
                if *extended {
                    flags |= KEYEVENTF_EXTENDEDKEY;
                }
                if !*pressed {
                    flags |= KEYEVENTF_KEYUP;
                }
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VIRTUAL_KEY(*virtual_key),
                            wScan: resolved_scan,
                            dwFlags: flags,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                }
            }
        };

        unsafe {
            SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_blocks_view_only_and_view_and_file_only_input() {
        let monitor = MonitorInfo {
            index: 0,
            name: "DISPLAY1".into(),
            width: 1920,
            height: 1080,
            refresh_rate_hz: 144,
            origin_x: 0,
            origin_y: 0,
            is_primary: true,
        };
        let ev = InputEvent::MouseMove { x: 0.5, y: 0.5 };
        assert!(matches!(
            InputInjector::inject(&ev, &monitor, PermissionTier::ViewOnly),
            Err(CaptureError::PermissionDenied(_))
        ));
        assert!(matches!(
            InputInjector::inject(&ev, &monitor, PermissionTier::ViewAndFileOnly),
            Err(CaptureError::PermissionDenied(_))
        ));
    }

    #[test]
    fn virtual_desktop_coord_normalization_maps_secondary_monitor() {
        let secondary = MonitorInfo {
            index: 1,
            name: "DISPLAY2".into(),
            width: 1920,
            height: 1080,
            refresh_rate_hz: 60,
            origin_x: 1920,
            origin_y: 0,
            is_primary: false,
        };
        let (dx, dy) = normalize_virtual_desktop_coords(0.0, 0.5, &secondary, 0, 0, 3840, 1080);
        assert!(dx > 32000 && dx < 33500);
        assert!(dy > 32000 && dy < 33500);
    }
}
