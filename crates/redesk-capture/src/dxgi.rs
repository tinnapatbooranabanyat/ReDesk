use redesk_core::protocol::{DirtyRect, ResolutionScale};
use thiserror::Error;
use windows::core::Interface;
use windows::Win32::Foundation::{HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIOutput1, IDXGIOutputDuplication, DXGI_ERROR_ACCESS_LOST,
    DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, DXGI_OUTDUPL_MOVE_RECT,
};

#[derive(Debug, Error)]
pub enum CaptureError {
    #[error("DXGI / D3D11 initialization failed: {0}")]
    Init(String),
    #[error("DXGI desktop duplication access lost (UAC/lock screen/mode switch)")]
    AccessLost,
    #[error("DXGI frame acquisition error: {0}")]
    Frame(String),
    #[error("permission denied: {0}")]
    PermissionDenied(String),
}

#[derive(Debug, Clone)]
pub struct CapturedFrame {
    pub width: u32,
    pub height: u32,
    pub rgba_bgra: Vec<u8>,
    pub dirty_rects: Vec<DirtyRect>,
}

#[derive(Debug, Clone)]
pub enum CaptureOutcome {
    Unchanged,
    Frame(CapturedFrame),
}

pub struct DxgiDuplicator {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    duplication: IDXGIOutputDuplication,
    staging: Option<ID3D11Texture2D>,
    bgra_scratch: Vec<u8>,
    width: u32,
    height: u32,
    monitor_index: u32,
}

impl DxgiDuplicator {
    pub fn new(monitor_index: u32) -> Result<Self, CaptureError> {
        unsafe {
            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .map_err(|e| CaptureError::Init(e.to_string()))?;

            let device = device.ok_or_else(|| CaptureError::Init("missing D3D11 device".into()))?;
            let context =
                context.ok_or_else(|| CaptureError::Init("missing D3D11 context".into()))?;

            let dxgi_device: IDXGIDevice =
                device.cast().map_err(|e| CaptureError::Init(e.to_string()))?;
            let adapter = dxgi_device
                .GetAdapter()
                .map_err(|e| CaptureError::Init(e.to_string()))?;
            let output = adapter
                .EnumOutputs(monitor_index)
                .map_err(|e| CaptureError::Init(e.to_string()))?;
            let output1: IDXGIOutput1 =
                output.cast().map_err(|e| CaptureError::Init(e.to_string()))?;
            let duplication = output1
                .DuplicateOutput(&device)
                .map_err(|e| CaptureError::Init(e.to_string()))?;

            let desc = duplication.GetDesc();
            let width = desc.ModeDesc.Width.max(1);
            let height = desc.ModeDesc.Height.max(1);

            Ok(Self {
                device,
                context,
                duplication,
                staging: None,
                bgra_scratch: Vec::new(),
                width,
                height,
                monitor_index,
            })
        }
    }

    pub fn reinitialize(&mut self) -> Result<(), CaptureError> {
        let fresh = Self::new(self.monitor_index)?;
        *self = fresh;
        Ok(())
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn acquire_frame(
        &mut self,
        timeout_ms: u32,
        scale: ResolutionScale,
    ) -> Result<CaptureOutcome, CaptureError> {
        unsafe {
            let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut resource = None;
            let hr = self
                .duplication
                .AcquireNextFrame(timeout_ms, &mut frame_info, &mut resource);

            if let Err(err) = hr {
                if err.code() == DXGI_ERROR_WAIT_TIMEOUT {
                    return Ok(CaptureOutcome::Unchanged);
                }
                if err.code() == DXGI_ERROR_ACCESS_LOST {
                    return Err(CaptureError::AccessLost);
                }
                return Err(CaptureError::Frame(err.to_string()));
            }

            let guard = FrameReleaseGuard(self.duplication.clone());

            if frame_info.AccumulatedFrames == 0 && frame_info.TotalMetadataBufferSize == 0 {
                drop(guard);
                return Ok(CaptureOutcome::Unchanged);
            }

            let dirty_rects = self.collect_dirty_rects(&frame_info);
            let Some(res) = resource else {
                drop(guard);
                return Ok(CaptureOutcome::Unchanged);
            };
            let gpu_tex: ID3D11Texture2D = res
                .cast()
                .map_err(|e| CaptureError::Frame(e.to_string()))?;

            let mut tex_desc = D3D11_TEXTURE2D_DESC::default();
            gpu_tex.GetDesc(&mut tex_desc);
            self.ensure_staging(tex_desc.Width, tex_desc.Height, tex_desc.Format)?;
            let staging = self.staging.as_ref().expect("staging texture ready");

            self.context.CopyResource(staging, &gpu_tex);

            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .map_err(|e| CaptureError::Frame(e.to_string()))?;

            let src_w = tex_desc.Width;
            let src_h = tex_desc.Height;
            let row_pitch = mapped.RowPitch as usize;
            let src_ptr = mapped.pData as *const u8;

            let needed = (src_w * src_h * 4) as usize;
            if self.bgra_scratch.len() != needed {
                self.bgra_scratch.resize(needed, 0);
            }
            for y in 0..src_h as usize {
                let row_src = std::slice::from_raw_parts(src_ptr.add(y * row_pitch), (src_w * 4) as usize);
                let row_dst_start = y * (src_w as usize) * 4;
                self.bgra_scratch[row_dst_start..row_dst_start + (src_w as usize) * 4]
                    .copy_from_slice(row_src);
            }

            self.context.Unmap(staging, 0);
            drop(guard);

            let coalesced = coalesce_dirty_rects(dirty_rects, src_w, src_h);

            let (out_w, out_h, out_buf, out_rects) = if scale == ResolutionScale::Scale100 {
                (src_w, src_h, self.bgra_scratch.clone(), coalesced)
            } else {
                let (tw, th) = scale.scale_dimensions(src_w, src_h);
                let scaled = downscale_bgra_nearest(&self.bgra_scratch, src_w, src_h, tw, th);
                let scaled_rects = coalesced
                    .into_iter()
                    .map(|r| scale_dirty_rect(r, src_w, src_h, tw, th))
                    .collect();
                (tw, th, scaled, scaled_rects)
            };

            Ok(CaptureOutcome::Frame(CapturedFrame {
                width: out_w,
                height: out_h,
                rgba_bgra: out_buf,
                dirty_rects: out_rects,
            }))
        }
    }

    unsafe fn ensure_staging(
        &mut self,
        width: u32,
        height: u32,
        format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT,
    ) -> Result<(), CaptureError> {
        if let Some(existing) = &self.staging {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            existing.GetDesc(&mut desc);
            if desc.Width == width && desc.Height == height && desc.Format == format {
                return Ok(());
            }
        }

        let staging_desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut tex = None;
        self.device
            .CreateTexture2D(&staging_desc, None, Some(&mut tex))
            .map_err(|e| CaptureError::Init(e.to_string()))?;
        self.staging = tex;
        Ok(())
    }

    unsafe fn collect_dirty_rects(&self, info: &DXGI_OUTDUPL_FRAME_INFO) -> Vec<DirtyRect> {
        let mut rects = Vec::new();
        if info.TotalMetadataBufferSize == 0 {
            return rects;
        }

        let mut move_buf_bytes = info.TotalMetadataBufferSize;
        let max_moves = (move_buf_bytes as usize)
            / std::mem::size_of::<DXGI_OUTDUPL_MOVE_RECT>().max(1);
        if max_moves > 0 {
            let mut move_rects = vec![DXGI_OUTDUPL_MOVE_RECT::default(); max_moves];
            if self
                .duplication
                .GetFrameMoveRects(
                    move_buf_bytes,
                    move_rects.as_mut_ptr(),
                    &mut move_buf_bytes,
                )
                .is_ok()
            {
                let count = (move_buf_bytes as usize) / std::mem::size_of::<DXGI_OUTDUPL_MOVE_RECT>();
                for mr in move_rects.into_iter().take(count) {
                    rects.push(rect_to_dirty(mr.DestinationRect));
                }
            }
        }

        let mut dirty_buf_bytes = info.TotalMetadataBufferSize;
        let max_dirty = (dirty_buf_bytes as usize) / std::mem::size_of::<RECT>().max(1);
        if max_dirty > 0 {
            let mut raw_rects = vec![RECT::default(); max_dirty];
            if self
                .duplication
                .GetFrameDirtyRects(
                    dirty_buf_bytes,
                    raw_rects.as_mut_ptr(),
                    &mut dirty_buf_bytes,
                )
                .is_ok()
            {
                let count = (dirty_buf_bytes as usize) / std::mem::size_of::<RECT>();
                for r in raw_rects.into_iter().take(count) {
                    let dr = rect_to_dirty(r);
                    if dr.width > 0 && dr.height > 0 {
                        rects.push(dr);
                    }
                }
            }
        }

        rects
    }
}

struct FrameReleaseGuard(IDXGIOutputDuplication);

impl Drop for FrameReleaseGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.ReleaseFrame();
        }
    }
}

fn coalesce_dirty_rects(rects: Vec<DirtyRect>, frame_w: u32, frame_h: u32) -> Vec<DirtyRect> {
    if rects.is_empty() {
        return vec![DirtyRect {
            x: 0,
            y: 0,
            width: frame_w as i32,
            height: frame_h as i32,
        }];
    }
    let total_px = (frame_w as i64) * (frame_h as i64);
    let mut dirty_px = 0i64;
    let mut min_x = frame_w as i32;
    let mut min_y = frame_h as i32;
    let mut max_x = 0i32;
    let mut max_y = 0i32;

    for r in &rects {
        let x1 = r.x.clamp(0, frame_w as i32);
        let y1 = r.y.clamp(0, frame_h as i32);
        let x2 = (r.x + r.width).clamp(x1, frame_w as i32);
        let y2 = (r.y + r.height).clamp(y1, frame_h as i32);
        if x2 > x1 && y2 > y1 {
            dirty_px += (x2 - x1) as i64 * (y2 - y1) as i64;
            min_x = min_x.min(x1);
            min_y = min_y.min(y1);
            max_x = max_x.max(x2);
            max_y = max_y.max(y2);
        }
    }

    if max_x <= min_x || max_y <= min_y {
        return vec![DirtyRect {
            x: 0,
            y: 0,
            width: frame_w as i32,
            height: frame_h as i32,
        }];
    }

    // Coalesce many fragmented dirty rects or large-screen updates into one bounding tile
    if rects.len() > 8 || dirty_px * 100 > total_px * 55 {
        vec![DirtyRect {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        }]
    } else {
        rects
    }
}

fn rect_to_dirty(r: RECT) -> DirtyRect {
    DirtyRect {
        x: r.left,
        y: r.top,
        width: (r.right - r.left).max(0),
        height: (r.bottom - r.top).max(0),
    }
}

fn scale_dirty_rect(r: DirtyRect, sw: u32, sh: u32, dw: u32, dh: u32) -> DirtyRect {
    let x = ((r.x as i64 * dw as i64) / sw as i64) as i32;
    let y = ((r.y as i64 * dh as i64) / sh as i64) as i32;
    let width = (((r.width as i64 * dw as i64) + sw as i64 - 1) / sw as i64).max(1) as i32;
    let height = (((r.height as i64 * dh as i64) + sh as i64 - 1) / sh as i64).max(1) as i32;
    DirtyRect {
        x: x.clamp(0, dw as i32),
        y: y.clamp(0, dh as i32),
        width: width.min(dw as i32 - x.max(0)),
        height: height.min(dh as i32 - y.max(0)),
    }
}

pub fn downscale_bgra_nearest(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut dst = vec![0u8; (dw * dh * 4) as usize];
    for dy in 0..dh {
        let sy = ((dy as u64 * sh as u64) / dh as u64).min(sh as u64 - 1) as u32;
        for dx in 0..dw {
            let sx = ((dx as u64 * sw as u64) / dw as u64).min(sw as u64 - 1) as u32;
            let si = ((sy * sw + sx) * 4) as usize;
            let di = ((dy * dw + dx) * 4) as usize;
            dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    dst
}
