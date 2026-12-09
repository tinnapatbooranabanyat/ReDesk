use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorInfo, LoadCursorW, CURSORINFO, CURSOR_SHOWING, HCURSOR, IDC_APPSTARTING, IDC_ARROW,
    IDC_CROSS, IDC_HAND, IDC_IBEAM, IDC_NO, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE,
    IDC_SIZEWE, IDC_WAIT,
};

/// Inspects the current global Windows cursor handle and returns the matching CSS cursor name.
pub fn detect_cursor_css_name() -> &'static str {
    unsafe {
        let mut info = CURSORINFO {
            cbSize: std::mem::size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        if GetCursorInfo(&mut info).is_err() {
            return "default";
        }
        if (info.flags.0 & CURSOR_SHOWING.0) == 0 {
            return "none";
        }

        let cur = info.hCursor;
        let checks: &[(windows::core::PCWSTR, &str)] = &[
            (IDC_ARROW, "default"),
            (IDC_HAND, "pointer"),
            (IDC_IBEAM, "text"),
            (IDC_WAIT, "wait"),
            (IDC_APPSTARTING, "progress"),
            (IDC_CROSS, "crosshair"),
            (IDC_SIZENS, "ns-resize"),
            (IDC_SIZEWE, "ew-resize"),
            (IDC_SIZENWSE, "nwse-resize"),
            (IDC_SIZENESW, "nesw-resize"),
            (IDC_SIZEALL, "move"),
            (IDC_NO, "not-allowed"),
        ];

        for &(res_id, css) in checks {
            if let Ok(stock) = LoadCursorW(None, res_id) {
                if stock == cur && stock != HCURSOR::default() {
                    return css;
                }
            }
        }
        "default"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_cursor_returns_valid_css_keyword() {
        let cur = detect_cursor_css_name();
        assert!(!cur.is_empty());
    }
}
