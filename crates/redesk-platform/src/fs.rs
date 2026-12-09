use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use chrono::{DateTime, Utc};
use redesk_core::protocol::{DriveInfo, FileEntry};
use thiserror::Error;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};

#[derive(Debug, Error)]
pub enum FsError {
    #[error("invalid path: {0}")]
    InvalidPath(String),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn list_drives() -> Vec<DriveInfo> {
    let mask = unsafe { GetLogicalDrives() };
    let mut drives = Vec::new();

    for i in 0..26u32 {
        if (mask & (1 << i)) == 0 {
            continue;
        }
        let letter_char = (b'A' + i as u8) as char;
        let root = format!("{}:\\", letter_char);
        let wide_root = to_wide_null(&root);

        let drive_type_code = unsafe { GetDriveTypeW(PCWSTR(wide_root.as_ptr())) };
        let drive_type = match drive_type_code {
            2 => "Removable",
            3 => "Fixed",
            4 => "Network",
            5 => "CD-ROM",
            6 => "RAM Disk",
            _ => "Unknown",
        }
        .to_string();

        let mut vol_name = [0u16; 256];
        let label = unsafe {
            let ok = GetVolumeInformationW(
                PCWSTR(wide_root.as_ptr()),
                Some(&mut vol_name),
                None,
                None,
                None,
                None,
            )
            .is_ok();
            if ok {
                let len = vol_name.iter().position(|&c| c == 0).unwrap_or(vol_name.len());
                String::from_utf16_lossy(&vol_name[..len])
            } else {
                String::new()
            }
        };

        let mut total_bytes = 0u64;
        let mut free_bytes = 0u64;
        unsafe {
            let _ = GetDiskFreeSpaceExW(
                PCWSTR(wide_root.as_ptr()),
                None,
                Some(&mut total_bytes),
                Some(&mut free_bytes),
            );
        }

        drives.push(DriveInfo {
            letter: root,
            label,
            drive_type,
            total_bytes,
            free_bytes,
        });
    }

    drives
}

pub fn list_directory(path: &str) -> Result<Vec<FileEntry>, FsError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(FsError::InvalidPath("empty path".to_string()));
    }
    let dir_path = Path::new(trimmed);
    if !dir_path.is_dir() {
        return Err(FsError::InvalidPath(format!(
            "not a directory: {}",
            trimmed
        )));
    }

    let mut entries = Vec::new();
    for entry_res in std::fs::read_dir(dir_path)? {
        let Ok(entry) = entry_res else { continue };
        let name = entry.file_name().to_string_lossy().to_string();
        let full_path = entry.path().to_string_lossy().to_string();
        let Ok(meta) = entry.metadata() else { continue };
        let is_dir = meta.is_dir();
        let size_bytes = if is_dir { 0 } else { meta.len() };
        let modified_at = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .and_then(|d| DateTime::<Utc>::from_timestamp(d.as_secs() as i64, 0))
            .map(|dt| dt.to_rfc3339())
            .unwrap_or_default();

        entries.push(FileEntry {
            name,
            path: full_path,
            is_dir,
            size_bytes,
            modified_at,
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(entries)
}

pub fn create_directory(path: &str) -> Result<PathBuf, FsError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(FsError::InvalidPath("empty folder path".to_string()));
    }
    let target = PathBuf::from(trimmed);
    std::fs::create_dir_all(&target)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drives_and_temp_directory_listing_work() {
        let drives = list_drives();
        assert!(!drives.is_empty());

        let base = std::env::temp_dir().join(format!("redesk_fs_test_{}", std::process::id()));
        let sub = base.join("nested_folder");
        create_directory(&sub.to_string_lossy()).expect("create dir");
        std::fs::write(base.join("sample.txt"), b"hello").expect("write file");

        let list = list_directory(&base.to_string_lossy()).expect("list dir");
        assert!(list.iter().any(|e| e.name == "nested_folder" && e.is_dir));
        assert!(list.iter().any(|e| e.name == "sample.txt" && !e.is_dir && e.size_bytes == 5));

        let _ = std::fs::remove_dir_all(&base);
    }
}
