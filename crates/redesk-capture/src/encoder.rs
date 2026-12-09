use std::time::{Duration, Instant};

use redesk_core::protocol::{
    DirtyRect, EncoderBackend, StreamQualityConfig, VideoFrameHeader,
};
use windows::core::PWSTR;
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, MFShutdown, MFStartup, MFTEnumEx, MFVideoFormat_H264, MFT_CATEGORY_VIDEO_ENCODER,
    MFT_ENUM_FLAG_HARDWARE, MFT_ENUM_FLAG_SORTANDFILTER, MFT_FRIENDLY_NAME_Attribute,
    MFT_REGISTER_TYPE_INFO, MF_VERSION, MFSTARTUP_NOSOCKET,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_MULTITHREADED,
};

use crate::dxgi::CapturedFrame;

/// Probes installed Windows Media Foundation Hardware Video Encoders
/// (NVIDIA NVENC, Intel QuickSync, AMD AMF) with software fallback.
pub fn probe_hardware_encoder() -> EncoderBackend {
    unsafe {
        let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let mf_ok = MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).is_ok();
        let mut detected = EncoderBackend::DirtyTiles;

        if mf_ok {
            let output_info = MFT_REGISTER_TYPE_INFO {
                guidMajorType: windows::Win32::Media::MediaFoundation::MFMediaType_Video,
                guidSubtype: MFVideoFormat_H264,
            };
            let mut activates: *mut Option<IMFActivate> = std::ptr::null_mut();
            let mut count: u32 = 0;

            let flags = MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER;
            if MFTEnumEx(
                MFT_CATEGORY_VIDEO_ENCODER,
                flags,
                None,
                Some(&output_info),
                &mut activates,
                &mut count,
            )
            .is_ok()
                && count > 0
                && !activates.is_null()
            {
                let slice = std::slice::from_raw_parts(activates, count as usize);
                for act in slice.iter().flatten() {
                    let mut name_ptr = PWSTR::null();
                    let mut len = 0u32;
                    if act
                        .GetAllocatedString(&MFT_FRIENDLY_NAME_Attribute, &mut name_ptr, &mut len)
                        .is_ok()
                        && !name_ptr.is_null()
                    {
                        let friendly =
                            String::from_utf16_lossy(std::slice::from_raw_parts(name_ptr.0, len as usize));
                        CoTaskMemFree(Some(name_ptr.0 as _));
                        let lower = friendly.to_lowercase();
                        if lower.contains("nvidia") || lower.contains("nvenc") {
                            detected = EncoderBackend::Nvenc;
                            break;
                        } else if lower.contains("intel") || lower.contains("quicksync") || lower.contains("qsv") {
                            detected = EncoderBackend::QuickSync;
                            break;
                        } else if lower.contains("amd") || lower.contains("amf") {
                            detected = EncoderBackend::Amf;
                            break;
                        }
                    }
                }
                CoTaskMemFree(Some(activates as _));
            }
            let _ = MFShutdown();
        }
        if com_ok {
            CoUninitialize();
        }
        detected
    }
}

#[derive(Debug, Clone)]
pub struct EncodedPacket {
    pub header: VideoFrameHeader,
    pub payload: Vec<u8>,
}

/// Real-time dynamic encoder & frame pacer supporting Dirty-Rect tile encoding
/// alongside hardware capability probing and live FPS/Scale/Bitrate adaptation.
pub struct VideoEncoderPipeline {
    pub backend: EncoderBackend,
    pub quality: StreamQualityConfig,
    pub monitor_hz: u32,
    sequence: u64,
    start_instant: Instant,
    last_frame_instant: Instant,
    force_keyframe: bool,
}

impl VideoEncoderPipeline {
    pub fn new(quality: StreamQualityConfig, monitor_hz: u32) -> Self {
        let probed = probe_hardware_encoder();
        Self {
            backend: probed,
            quality,
            monitor_hz: monitor_hz.max(24),
            sequence: 0,
            start_instant: Instant::now(),
            last_frame_instant: Instant::now() - Duration::from_secs(1),
            force_keyframe: true,
        }
    }

    pub fn update_quality(&mut self, quality: StreamQualityConfig, monitor_hz: u32) {
        let scale_changed = self.quality.resolution_scale != quality.resolution_scale
            || self.quality.monitor_index != quality.monitor_index;
        self.quality = quality;
        self.monitor_hz = monitor_hz.max(24);
        if scale_changed {
            self.force_keyframe = true;
        }
    }

    pub fn target_frame_interval(&self) -> Duration {
        let fps = self.quality.fps_mode.target_fps(self.monitor_hz).max(1);
        Duration::from_micros(1_000_000 / fps as u64)
    }

    pub fn should_pace_wait(&self) -> Option<Duration> {
        let elapsed = self.last_frame_instant.elapsed();
        let interval = self.target_frame_interval();
        if elapsed < interval {
            Some(interval - elapsed)
        } else {
            None
        }
    }

    pub fn encode_frame(&mut self, frame: &CapturedFrame) -> EncodedPacket {
        self.last_frame_instant = Instant::now();
        self.sequence += 1;
        let is_key = self.force_keyframe || self.sequence == 1;
        self.force_keyframe = false;

        let rects = if is_key {
            vec![DirtyRect {
                x: 0,
                y: 0,
                width: frame.width as i32,
                height: frame.height as i32,
            }]
        } else {
            normalize_dirty_rects(&frame.dirty_rects, frame.width, frame.height)
        };

        let jpeg_q = self.quality.quality_preset.jpeg_quality();
        let payload = encode_jpeg_tiles(frame.width, frame.height, &frame.rgba_bgra, &rects, jpeg_q);
        let header = VideoFrameHeader {
            sequence: self.sequence,
            timestamp_us: self.start_instant.elapsed().as_micros() as u64,
            width: frame.width,
            height: frame.height,
            keyframe: is_key,
            codec: EncoderBackend::DirtyTiles,
            dirty_rects: rects,
            payload_len: payload.len() as u32,
        };

        EncodedPacket { header, payload }
    }
}

fn normalize_dirty_rects(rects: &[DirtyRect], width: u32, height: u32) -> Vec<DirtyRect> {
    let mut out = Vec::new();
    for r in rects {
        let x = r.x.clamp(0, width as i32);
        let y = r.y.clamp(0, height as i32);
        let w = r.width.min(width as i32 - x);
        let h = r.height.min(height as i32 - y);
        if w > 0 && h > 0 {
            out.push(DirtyRect { x, y, width: w, height: h });
        }
    }
    if out.is_empty() {
        out.push(DirtyRect {
            x: 0,
            y: 0,
            width: width as i32,
            height: height as i32,
        });
    }
    out
}

/// Compact Dirty-Rect JPEG tile wire format:
/// [magic: "RDKJ"][tile_count: u16] + per tile: [x: u16, y: u16, w: u16, h: u16, jpeg_len: u32, jpeg_bytes...]
pub fn encode_jpeg_tiles(
    frame_w: u32,
    frame_h: u32,
    bgra: &[u8],
    rects: &[DirtyRect],
    quality: u8,
) -> Vec<u8> {
    let mut valid = Vec::with_capacity(rects.len());
    for r in rects {
        let x = r.x.clamp(0, frame_w as i32) as u16;
        let y = r.y.clamp(0, frame_h as i32) as u16;
        let w = (r.width.min(frame_w as i32 - x as i32)).max(0) as u16;
        let h = (r.height.min(frame_h as i32 - y as i32)).max(0) as u16;
        if w > 0 && h > 0 {
            valid.push((x, y, w, h));
        }
    }
    let count = valid.len().min(u16::MAX as usize) as u16;
    let mut out = Vec::with_capacity(6 + valid.len() * 4096);
    out.extend_from_slice(b"RDKJ");
    out.extend_from_slice(&count.to_le_bytes());

    let mut tile_scratch = Vec::new();
    let mut jpeg_buf = Vec::new();

    for (x, y, w, h) in valid.into_iter().take(count as usize) {
        let src_slice: &[u8] = if x == 0 && w as u32 == frame_w {
            let start = (y as usize * frame_w as usize) * 4;
            let end = start + (w as usize * h as usize * 4);
            if end <= bgra.len() {
                &bgra[start..end]
            } else {
                &[]
            }
        } else {
            tile_scratch.clear();
            tile_scratch.reserve(w as usize * h as usize * 4);
            for row in 0..h as usize {
                let src_y = y as usize + row;
                let row_start = (src_y * frame_w as usize + x as usize) * 4;
                let row_end = row_start + (w as usize) * 4;
                if row_end <= bgra.len() {
                    tile_scratch.extend_from_slice(&bgra[row_start..row_end]);
                }
            }
            &tile_scratch
        };

        if src_slice.len() < (w as usize * h as usize * 4) {
            continue;
        }

        jpeg_buf.clear();
        let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg_buf, quality.clamp(25, 96));
        encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_2_0);
        if encoder
            .encode(src_slice, w, h, jpeg_encoder::ColorType::Bgra)
            .is_ok()
        {
            out.extend_from_slice(&x.to_le_bytes());
            out.extend_from_slice(&y.to_le_bytes());
            out.extend_from_slice(&w.to_le_bytes());
            out.extend_from_slice(&h.to_le_bytes());
            out.extend_from_slice(&(jpeg_buf.len() as u32).to_le_bytes());
            out.extend_from_slice(&jpeg_buf);
        }
    }

    out
}

/// Compact Dirty-Rect RGBA tile wire format:
/// [magic: "RDKT"][tile_count: u16] + per tile: [x: u16, y: u16, w: u16, h: u16, rgba bytes...]
pub fn encode_dirty_tiles(
    frame_w: u32,
    _frame_h: u32,
    bgra: &[u8],
    rects: &[DirtyRect],
) -> Vec<u8> {
    let count = rects.len().min(u16::MAX as usize) as u16;
    let mut out = Vec::with_capacity(6 + rects.len() * 8);
    out.extend_from_slice(b"RDKT");
    out.extend_from_slice(&count.to_le_bytes());

    for r in rects.iter().take(count as usize) {
        let x = r.x.max(0) as u16;
        let y = r.y.max(0) as u16;
        let w = r.width.max(0) as u16;
        let h = r.height.max(0) as u16;
        out.extend_from_slice(&x.to_le_bytes());
        out.extend_from_slice(&y.to_le_bytes());
        out.extend_from_slice(&w.to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes());

        for row in 0..h as usize {
            let src_y = y as usize + row;
            let row_start = (src_y * frame_w as usize + x as usize) * 4;
            let row_end = row_start + (w as usize) * 4;
            if row_end <= bgra.len() {
                for px in bgra[row_start..row_end].chunks_exact(4) {
                    // Convert BGRA (DXGI native) -> RGBA (Canvas ImageData native)
                    out.push(px[2]);
                    out.push(px[1]);
                    out.push(px[0]);
                    out.push(px[3]);
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_tile_encoder_converts_bgra_rect_to_rgba_wire_format() {
        // 4x4 BGRA frame
        let mut bgra = vec![0u8; 4 * 4 * 4];
        // Pixel at (1, 1): B=10, G=20, R=30, A=255
        let idx = (4 + 1) * 4;
        bgra[idx] = 10;
        bgra[idx + 1] = 20;
        bgra[idx + 2] = 30;
        bgra[idx + 3] = 255;

        let encoded = encode_dirty_tiles(
            4,
            4,
            &bgra,
            &[DirtyRect {
                x: 1,
                y: 1,
                width: 1,
                height: 1,
            }],
        );
        assert_eq!(&encoded[0..4], b"RDKT");
        assert_eq!(u16::from_le_bytes([encoded[4], encoded[5]]), 1);
        assert_eq!(u16::from_le_bytes([encoded[6], encoded[7]]), 1); // x
        assert_eq!(u16::from_le_bytes([encoded[8], encoded[9]]), 1); // y
        assert_eq!(u16::from_le_bytes([encoded[10], encoded[11]]), 1); // w
        assert_eq!(u16::from_le_bytes([encoded[12], encoded[13]]), 1); // h
        // RGBA pixel
        assert_eq!(&encoded[14..18], &[30, 20, 10, 255]);
    }

    #[test]
    fn jpeg_tile_encoder_writes_valid_rdkj_and_jpeg_markers() {
        let mut bgra = vec![0u8; 32 * 32 * 4];
        for px in bgra.chunks_exact_mut(4) {
            px[0] = 200;
            px[1] = 120;
            px[2] = 40;
            px[3] = 255;
        }
        let encoded = encode_jpeg_tiles(
            32,
            32,
            &bgra,
            &[DirtyRect {
                x: 4,
                y: 4,
                width: 16,
                height: 16,
            }],
            75,
        );
        assert_eq!(&encoded[0..4], b"RDKJ");
        assert_eq!(u16::from_le_bytes([encoded[4], encoded[5]]), 1);
        let jpg_len = u32::from_le_bytes([encoded[14], encoded[15], encoded[16], encoded[17]]) as usize;
        assert!(jpg_len > 32);
        assert_eq!(&encoded[18..20], &[0xFF, 0xD8]); // JPEG SOI
        assert_eq!(&encoded[18 + jpg_len - 2..18 + jpg_len], &[0xFF, 0xD9]); // JPEG EOI
    }
}
