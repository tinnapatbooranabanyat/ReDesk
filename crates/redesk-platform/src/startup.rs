use serde::{Deserialize, Serialize};
use thiserror::Error;
use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ, REG_VALUE_TYPE,
};

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "ReDesk";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StartupConfig {
    pub enabled: bool,
    pub start_minimized: bool,
}

#[derive(Debug, Error)]
pub enum StartupError {
    #[error("registry error: {0}")]
    Registry(String),
    #[error("failed to locate current executable: {0}")]
    ExePath(String),
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn get_startup_config() -> Result<StartupConfig, StartupError> {
    let subkey = to_wide_null(RUN_SUBKEY);
    let val_name = to_wide_null(VALUE_NAME);
    let mut hkey = HKEY::default();

    unsafe {
        let open_err = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        );
        if open_err == ERROR_FILE_NOT_FOUND {
            return Ok(StartupConfig {
                enabled: false,
                start_minimized: false,
            });
        }
        open_err
            .ok()
            .map_err(|e| StartupError::Registry(e.to_string()))?;

        let mut buf = vec![0u16; 1024];
        let mut byte_len = (buf.len() * 2) as u32;
        let mut reg_type = REG_VALUE_TYPE::default();
        let query_err = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            Some(&mut reg_type),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut byte_len),
        );
        let _ = RegCloseKey(hkey);

        if query_err == ERROR_FILE_NOT_FOUND {
            return Ok(StartupConfig {
                enabled: false,
                start_minimized: false,
            });
        }
        query_err
            .ok()
            .map_err(|e| StartupError::Registry(e.to_string()))?;

        let u16_len = (byte_len as usize) / 2;
        let raw = String::from_utf16_lossy(&buf[..u16_len])
            .trim_end_matches('\0')
            .to_string();
        Ok(StartupConfig {
            enabled: !raw.is_empty(),
            start_minimized: raw.contains("--minimized"),
        })
    }
}

pub fn set_startup_config(
    enabled: bool,
    start_minimized: bool,
) -> Result<StartupConfig, StartupError> {
    let exe_path = std::env::current_exe()
        .map_err(|e| StartupError::ExePath(e.to_string()))?
        .to_string_lossy()
        .to_string();

    set_startup_config_with_exe(enabled, start_minimized, &exe_path, VALUE_NAME)
}

pub fn set_startup_config_with_exe(
    enabled: bool,
    start_minimized: bool,
    exe_path: &str,
    value_name: &str,
) -> Result<StartupConfig, StartupError> {
    let subkey = to_wide_null(RUN_SUBKEY);
    let val_name = to_wide_null(value_name);
    let mut hkey = HKEY::default();

    unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_WRITE,
            &mut hkey,
        )
        .ok()
        .map_err(|e| StartupError::Registry(e.to_string()))?;

        if !enabled {
            let del_err = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
            let _ = RegCloseKey(hkey);
            if del_err != ERROR_FILE_NOT_FOUND {
                del_err
                    .ok()
                    .map_err(|e| StartupError::Registry(e.to_string()))?;
            }
            return Ok(StartupConfig {
                enabled: false,
                start_minimized,
            });
        }

        let cmd = if start_minimized {
            format!("\"{}\" --minimized", exe_path)
        } else {
            format!("\"{}\"", exe_path)
        };
        let wide_cmd = to_wide_null(&cmd);
        let bytes = std::slice::from_raw_parts(
            wide_cmd.as_ptr() as *const u8,
            wide_cmd.len() * std::mem::size_of::<u16>(),
        );

        let set_res = RegSetValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            0,
            REG_SZ,
            Some(bytes),
        )
        .ok()
        .map_err(|e| StartupError::Registry(e.to_string()));
        let _ = RegCloseKey(hkey);
        set_res?;

        Ok(StartupConfig {
            enabled: true,
            start_minimized,
        })
    }
}
