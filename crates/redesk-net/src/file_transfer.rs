use std::path::{Path, PathBuf};
use std::time::Instant;

use redesk_core::permissions::{PermissionGuard, PermissionTier};
use redesk_core::protocol::{DriveInfo, FileControlMessage, FileEntry, FILE_CHUNK_SIZE};
use redesk_platform::fs::{create_directory, list_directory, list_drives};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

use crate::transport::{recv_json_frame, send_json_frame, PRIORITY_FILE};

#[derive(Debug, Error)]
pub enum FileTransferError {
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    #[error("QUIC error: {0}")]
    Quic(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("remote error: {0}")]
    Remote(String),
    #[error("BLAKE3 integrity verification failed")]
    HashMismatch,
    #[error("transfer cancelled")]
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileTransferProgressDto {
    pub transfer_id: String,
    pub file_name: String,
    pub source_path: String,
    pub destination_path: String,
    pub direction: String,
    pub bytes_done: u64,
    pub total_bytes: u64,
    pub speed_bps: u64,
    pub status: String,
    pub blake3_verified: bool,
    pub error: Option<String>,
}

fn sanitize_file_name(name: &str) -> Result<String, FileTransferError> {
    let base = Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && *s != "." && *s != "..")
        .ok_or_else(|| FileTransferError::Remote("invalid file name".to_string()))?;
    Ok(base.to_string())
}

async fn write_chunk_stream<F: FnMut(u64, u64)>(
    send: &mut quinn::SendStream,
    file_path: &Path,
    total_bytes: u64,
    cancel: &CancellationToken,
    mut on_progress: F,
) -> Result<String, FileTransferError> {
    let mut file = tokio::fs::File::open(file_path).await?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; FILE_CHUNK_SIZE];
    let mut sent = 0u64;
    let started = Instant::now();

    loop {
        if cancel.is_cancelled() {
            let _ = send.write_all(&0u32.to_be_bytes()).await;
            return Err(FileTransferError::Cancelled);
        }
        let n = file.read(&mut buf).await?;
        if n == 0 {
            send.write_all(&0u32.to_be_bytes())
                .await
                .map_err(|e| FileTransferError::Quic(e.to_string()))?;
            break;
        }
        hasher.update(&buf[..n]);
        send.write_all(&(n as u32).to_be_bytes())
            .await
            .map_err(|e| FileTransferError::Quic(e.to_string()))?;
        send.write_all(&buf[..n])
            .await
            .map_err(|e| FileTransferError::Quic(e.to_string()))?;
        sent += n as u64;
        let elapsed_ms = started.elapsed().as_millis().max(1) as u64;
        let bps = (sent * 1000) / elapsed_ms;
        on_progress(sent.min(total_bytes), bps);
    }

    Ok(hasher.finalize().to_hex().to_string())
}

async fn recv_chunk_stream<F: FnMut(u64, u64)>(
    recv: &mut quinn::RecvStream,
    dest_path: &Path,
    total_bytes: u64,
    cancel: &CancellationToken,
    mut on_progress: F,
) -> Result<String, FileTransferError> {
    if let Some(parent) = dest_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let part_path = PathBuf::from(format!("{}.redesk.part", dest_path.to_string_lossy()));
    let mut file = tokio::fs::File::create(&part_path).await?;
    let mut hasher = blake3::Hasher::new();
    let mut received = 0u64;
    let started = Instant::now();

    loop {
        if cancel.is_cancelled() {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(FileTransferError::Cancelled);
        }

        let mut len_buf = [0u8; 4];
        if let Err(e) = recv.read_exact(&mut len_buf).await {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(FileTransferError::Quic(e.to_string()));
        }
        let chunk_len = u32::from_be_bytes(len_buf) as usize;
        if chunk_len == 0 {
            break;
        }
        if chunk_len > FILE_CHUNK_SIZE * 2 {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(FileTransferError::Remote("invalid chunk size".to_string()));
        }
        let mut chunk = vec![0u8; chunk_len];
        if let Err(e) = recv.read_exact(&mut chunk).await {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(FileTransferError::Quic(e.to_string()));
        }

        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        received += chunk_len as u64;
        let elapsed_ms = started.elapsed().as_millis().max(1) as u64;
        let bps = (received * 1000) / elapsed_ms;
        on_progress(received.min(total_bytes), bps);
    }

    file.flush().await?;
    drop(file);

    let computed_hex = hasher.finalize().to_hex().to_string();
    let msg: FileControlMessage = recv_json_frame(recv)
        .await
        .map_err(|e| FileTransferError::Quic(e.to_string()))?;

    match msg {
        FileControlMessage::TransferComplete { blake3_hex, .. } => {
            if blake3_hex != computed_hex {
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(FileTransferError::HashMismatch);
            }
            if dest_path.exists() {
                let _ = tokio::fs::remove_file(dest_path).await;
            }
            tokio::fs::rename(&part_path, dest_path).await?;
            Ok(computed_hex)
        }
        FileControlMessage::CancelTransfer { .. } => {
            let _ = tokio::fs::remove_file(&part_path).await;
            Err(FileTransferError::Cancelled)
        }
        FileControlMessage::Error { message } => {
            let _ = tokio::fs::remove_file(&part_path).await;
            Err(FileTransferError::Remote(message))
        }
        _ => {
            let _ = tokio::fs::remove_file(&part_path).await;
            Err(FileTransferError::Remote(
                "unexpected transfer terminator".to_string(),
            ))
        }
    }
}

/// Host-side low-priority QUIC stream handler for browsing & chunked transfers.
pub async fn handle_host_file_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    permission: PermissionTier,
) -> Result<(), FileTransferError> {
    let _ = send.set_priority(PRIORITY_FILE);

    if let Err(err) = PermissionGuard::check_file_transfer(permission) {
        let _ = send_json_frame(
            &mut send,
            &FileControlMessage::Error {
                message: err.to_string(),
            },
        )
        .await;
        let _ = send.finish();
        return Err(FileTransferError::PermissionDenied(err.to_string()));
    }

    let req: FileControlMessage = recv_json_frame(&mut recv)
        .await
        .map_err(|e| FileTransferError::Quic(e.to_string()))?;

    match req {
        FileControlMessage::ListDrives => {
            let drives = list_drives();
            send_json_frame(&mut send, &FileControlMessage::ListDrivesOk { drives }).await?;
        }
        FileControlMessage::ListDir { path } => match list_directory(&path) {
            Ok(entries) => {
                send_json_frame(&mut send, &FileControlMessage::ListDirOk { entries }).await?;
            }
            Err(e) => {
                send_json_frame(
                    &mut send,
                    &FileControlMessage::Error {
                        message: e.to_string(),
                    },
                )
                .await?;
            }
        },
        FileControlMessage::CreateDir { path } => match create_directory(&path) {
            Ok(_) => send_json_frame(&mut send, &FileControlMessage::CreateDirOk).await?,
            Err(e) => {
                send_json_frame(
                    &mut send,
                    &FileControlMessage::Error {
                        message: e.to_string(),
                    },
                )
                .await?;
            }
        },
        FileControlMessage::UploadInit {
            transfer_id,
            remote_dir,
            file_name,
            total_bytes,
        } => {
            let safe_name = sanitize_file_name(&file_name)?;
            let dest_path = Path::new(&remote_dir).join(&safe_name);
            let cancel = CancellationToken::new();
            match recv_chunk_stream(&mut recv, &dest_path, total_bytes, &cancel, |_, _| {}).await {
                Ok(blake3_hex) => {
                    send_json_frame(
                        &mut send,
                        &FileControlMessage::TransferComplete {
                            transfer_id,
                            blake3_hex,
                        },
                    )
                    .await?;
                }
                Err(e) => {
                    let _ = send_json_frame(
                        &mut send,
                        &FileControlMessage::Error {
                            message: e.to_string(),
                        },
                    )
                    .await;
                    let _ = send.finish();
                    return Err(e);
                }
            }
        }
        FileControlMessage::DownloadInit {
            transfer_id,
            remote_path,
        } => {
            let path = Path::new(&remote_path);
            let meta = match tokio::fs::metadata(path).await {
                Ok(m) if m.is_file() => m,
                Ok(_) => {
                    send_json_frame(
                        &mut send,
                        &FileControlMessage::Error {
                            message: "target is not a file".to_string(),
                        },
                    )
                    .await?;
                    return Ok(());
                }
                Err(e) => {
                    send_json_frame(
                        &mut send,
                        &FileControlMessage::Error {
                            message: e.to_string(),
                        },
                    )
                    .await?;
                    return Ok(());
                }
            };
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("download.bin")
                .to_string();
            let total_bytes = meta.len();

            send_json_frame(
                &mut send,
                &FileControlMessage::DownloadHeader {
                    transfer_id: transfer_id.clone(),
                    file_name,
                    total_bytes,
                },
            )
            .await?;

            let cancel = CancellationToken::new();
            let blake3_hex =
                write_chunk_stream(&mut send, path, total_bytes, &cancel, |_, _| {}).await?;
            send_json_frame(
                &mut send,
                &FileControlMessage::TransferComplete {
                    transfer_id,
                    blake3_hex,
                },
            )
            .await?;
        }
        _ => {
            send_json_frame(
                &mut send,
                &FileControlMessage::Error {
                    message: "unsupported file request".to_string(),
                },
            )
            .await?;
        }
    }
    let _ = send.finish();
    Ok(())
}

// --- Client-side helpers over low-priority QUIC stream ---

pub async fn client_list_drives(conn: &quinn::Connection) -> Result<Vec<DriveInfo>, FileTransferError> {
    let (mut send, mut recv) = conn
        .open_bi()
        .await
        .map_err(|e| FileTransferError::Quic(e.to_string()))?;
    let _ = send.set_priority(PRIORITY_FILE);
    send_json_frame(&mut send, &FileControlMessage::ListDrives).await?;
    let reply: FileControlMessage = recv_json_frame(&mut recv).await?;
    match reply {
        FileControlMessage::ListDrivesOk { drives } => Ok(drives),
        FileControlMessage::Error { message } => Err(FileTransferError::Remote(message)),
        _ => Err(FileTransferError::Remote("unexpected reply".to_string())),
    }
}

pub async fn client_list_dir(
    conn: &quinn::Connection,
    path: &str,
) -> Result<Vec<FileEntry>, FileTransferError> {
    let (mut send, mut recv) = conn
        .open_bi()
        .await
        .map_err(|e| FileTransferError::Quic(e.to_string()))?;
    let _ = send.set_priority(PRIORITY_FILE);
    send_json_frame(
        &mut send,
        &FileControlMessage::ListDir {
            path: path.to_string(),
        },
    )
    .await?;
    let reply: FileControlMessage = recv_json_frame(&mut recv).await?;
    match reply {
        FileControlMessage::ListDirOk { entries } => Ok(entries),
        FileControlMessage::Error { message } => Err(FileTransferError::Remote(message)),
        _ => Err(FileTransferError::Remote("unexpected reply".to_string())),
    }
}

pub async fn client_create_dir(
    conn: &quinn::Connection,
    path: &str,
) -> Result<(), FileTransferError> {
    let (mut send, mut recv) = conn
        .open_bi()
        .await
        .map_err(|e| FileTransferError::Quic(e.to_string()))?;
    let _ = send.set_priority(PRIORITY_FILE);
    send_json_frame(
        &mut send,
        &FileControlMessage::CreateDir {
            path: path.to_string(),
        },
    )
    .await?;
    let reply: FileControlMessage = recv_json_frame(&mut recv).await?;
    match reply {
        FileControlMessage::CreateDirOk => Ok(()),
        FileControlMessage::Error { message } => Err(FileTransferError::Remote(message)),
        _ => Err(FileTransferError::Remote("unexpected reply".to_string())),
    }
}

pub async fn client_upload_file<F: FnMut(FileTransferProgressDto)>(
    conn: &quinn::Connection,
    transfer_id: String,
    local_path: &Path,
    remote_dir: &str,
    cancel: CancellationToken,
    mut emit: F,
) -> Result<FileTransferProgressDto, FileTransferError> {
    let meta = tokio::fs::metadata(local_path).await?;
    let total_bytes = meta.len();
    let file_name = local_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("upload.bin")
        .to_string();
    let dest_display = Path::new(remote_dir)
        .join(&file_name)
        .to_string_lossy()
        .to_string();

    let (mut send, mut recv) = conn
        .open_bi()
        .await
        .map_err(|e| FileTransferError::Quic(e.to_string()))?;
    let _ = send.set_priority(PRIORITY_FILE);

    send_json_frame(
        &mut send,
        &FileControlMessage::UploadInit {
            transfer_id: transfer_id.clone(),
            remote_dir: remote_dir.to_string(),
            file_name: file_name.clone(),
            total_bytes,
        },
    )
    .await?;

    let src_display = local_path.to_string_lossy().to_string();
    let blake3_hex = write_chunk_stream(&mut send, local_path, total_bytes, &cancel, |done, bps| {
        emit(FileTransferProgressDto {
            transfer_id: transfer_id.clone(),
            file_name: file_name.clone(),
            source_path: src_display.clone(),
            destination_path: dest_display.clone(),
            direction: "upload".to_string(),
            bytes_done: done,
            total_bytes,
            speed_bps: bps,
            status: "in_progress".to_string(),
            blake3_verified: false,
            error: None,
        });
    })
    .await?;

    send_json_frame(
        &mut send,
        &FileControlMessage::TransferComplete {
            transfer_id: transfer_id.clone(),
            blake3_hex: blake3_hex.clone(),
        },
    )
    .await?;

    let reply: FileControlMessage = recv_json_frame(&mut recv).await?;
    match reply {
        FileControlMessage::TransferComplete {
            blake3_hex: remote_hex,
            ..
        } if remote_hex == blake3_hex => {
            let final_dto = FileTransferProgressDto {
                transfer_id,
                file_name,
                source_path: src_display,
                destination_path: dest_display,
                direction: "upload".to_string(),
                bytes_done: total_bytes,
                total_bytes,
                speed_bps: 0,
                status: "completed".to_string(),
                blake3_verified: true,
                error: None,
            };
            emit(final_dto.clone());
            Ok(final_dto)
        }
        FileControlMessage::Error { message } => Err(FileTransferError::Remote(message)),
        _ => Err(FileTransferError::HashMismatch),
    }
}

pub async fn client_download_file<F: FnMut(FileTransferProgressDto)>(
    conn: &quinn::Connection,
    transfer_id: String,
    remote_path: &str,
    local_dir: &Path,
    cancel: CancellationToken,
    mut emit: F,
) -> Result<FileTransferProgressDto, FileTransferError> {
    let (mut send, mut recv) = conn
        .open_bi()
        .await
        .map_err(|e| FileTransferError::Quic(e.to_string()))?;
    let _ = send.set_priority(PRIORITY_FILE);

    send_json_frame(
        &mut send,
        &FileControlMessage::DownloadInit {
            transfer_id: transfer_id.clone(),
            remote_path: remote_path.to_string(),
        },
    )
    .await?;

    let header: FileControlMessage = recv_json_frame(&mut recv).await?;
    let (file_name, total_bytes) = match header {
        FileControlMessage::DownloadHeader {
            file_name,
            total_bytes,
            ..
        } => (sanitize_file_name(&file_name)?, total_bytes),
        FileControlMessage::Error { message } => return Err(FileTransferError::Remote(message)),
        _ => {
            return Err(FileTransferError::Remote(
                "unexpected download header".to_string(),
            ))
        }
    };

    let dest_path = local_dir.join(&file_name);
    let dest_display = dest_path.to_string_lossy().to_string();

    recv_chunk_stream(&mut recv, &dest_path, total_bytes, &cancel, |done, bps| {
        emit(FileTransferProgressDto {
            transfer_id: transfer_id.clone(),
            file_name: file_name.clone(),
            source_path: remote_path.to_string(),
            destination_path: dest_display.clone(),
            direction: "download".to_string(),
            bytes_done: done,
            total_bytes,
            speed_bps: bps,
            status: "in_progress".to_string(),
            blake3_verified: false,
            error: None,
        });
    })
    .await?;

    let final_dto = FileTransferProgressDto {
        transfer_id,
        file_name,
        source_path: remote_path.to_string(),
        destination_path: dest_display,
        direction: "download".to_string(),
        bytes_done: total_bytes,
        total_bytes,
        speed_bps: 0,
        status: "completed".to_string(),
        blake3_verified: true,
        error: None,
    };
    emit(final_dto.clone());
    Ok(final_dto)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialer::dial_peer;
    use crate::transport::QuicNode;

    #[tokio::test]
    async fn chunked_128kb_blake3_upload_and_download_over_quic() {
        let dir = std::env::temp_dir().join(format!("redesk_ft_test_{}", std::process::id()));
        let remote_dir = dir.join("remote");
        let local_dir = dir.join("local");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&remote_dir).unwrap();
        std::fs::create_dir_all(&local_dir).unwrap();

        // 400 KB pattern (> 3 chunks of 128 KB)
        let payload: Vec<u8> = (0..(400 * 1024)).map(|i| ((i * 31) % 251) as u8).collect();
        let src_file = local_dir.join("bundle.bin");
        std::fs::write(&src_file, &payload).unwrap();

        let host_node = QuicNode::bind_port(0).unwrap();
        let port = host_node.local_addr.port();
        let client_node = QuicNode::bind_port(0).unwrap();

        let (done_tx, done_rx) = tokio::sync::oneshot::channel::<()>();
        let server_task = tokio::spawn(async move {
            let inc = host_node.endpoint.accept().await.unwrap();
            let conn = inc.await.unwrap();
            // Handle 2 streams (1 upload, 1 download)
            for _ in 0..2 {
                let (s, r) = conn.accept_bi().await.unwrap();
                handle_host_file_stream(s, r, PermissionTier::ViewAndFileOnly)
                    .await
                    .unwrap();
            }
            let _ = done_rx.await;
        });

        let (conn, _) = dial_peer(&client_node, &format!("127.0.0.1:{}", port))
            .await
            .unwrap();

        let up_res = client_upload_file(
            &conn,
            "tx-up-1".into(),
            &src_file,
            &remote_dir.to_string_lossy(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap();
        assert!(up_res.blake3_verified);
        assert_eq!(std::fs::read(remote_dir.join("bundle.bin")).unwrap(), payload);

        let dl_dir = dir.join("downloaded");
        std::fs::create_dir_all(&dl_dir).unwrap();
        let dl_res = client_download_file(
            &conn,
            "tx-dl-1".into(),
            &remote_dir.join("bundle.bin").to_string_lossy(),
            &dl_dir,
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap();
        assert!(dl_res.blake3_verified);
        assert_eq!(std::fs::read(dl_dir.join("bundle.bin")).unwrap(), payload);

        let _ = done_tx.send(());
        server_task.await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn control_only_tier_blocks_file_transfer() {
        let host_node = QuicNode::bind_port(0).unwrap();
        let port = host_node.local_addr.port();
        let client_node = QuicNode::bind_port(0).unwrap();

        let (done_tx, done_rx) = tokio::sync::oneshot::channel::<()>();
        let server_task = tokio::spawn(async move {
            let inc = host_node.endpoint.accept().await.unwrap();
            let conn = inc.await.unwrap();
            let (s, r) = conn.accept_bi().await.unwrap();
            let res = handle_host_file_stream(s, r, PermissionTier::ControlOnly).await;
            assert!(matches!(res, Err(FileTransferError::PermissionDenied(_))));
            let _ = done_rx.await;
        });

        let (conn, _) = dial_peer(&client_node, &format!("127.0.0.1:{}", port))
            .await
            .unwrap();
        let err = client_list_drives(&conn).await.unwrap_err();
        assert!(matches!(err, FileTransferError::Remote(_)));
        let _ = done_tx.send(());
        server_task.await.unwrap();
    }
}
