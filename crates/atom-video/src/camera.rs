use nokhwa::Camera;
use nokhwa::pixel_format::RgbAFormat;
use nokhwa::utils::{ApiBackend, CameraIndex, RequestedFormat, RequestedFormatType};
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

#[derive(Default)]
pub(crate) struct LatestFrame {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) seq: u64,
    pub(crate) rgba: Vec<u8>,
}

/// Enumerates connected video capture devices using the native OS backend.
/// Returns an empty list on error instead of panicking.
pub fn list_camera_devices() -> Vec<String> {
    match nokhwa::query(ApiBackend::Auto) {
        Ok(list) => list.into_iter().map(|info| info.human_name()).collect(),
        Err(_) => Vec::new(),
    }
}

/// Center-crops and resizes an RGBA8888 image to `dst_w x dst_h` without stretching.
pub fn resize_rgba_cover(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
    dst: &mut Vec<u8>,
) {
    let needed = (dst_w as usize) * (dst_h as usize) * 4;
    dst.resize(needed, 0);
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return;
    }
    let expected_src = (src_w as usize) * (src_h as usize) * 4;
    if src.len() < expected_src {
        return;
    }

    let src_aspect = src_w as f32 / src_h as f32;
    let dst_aspect = dst_w as f32 / dst_h as f32;

    let (crop_w, crop_h) = if src_aspect > dst_aspect {
        ((src_h as f32 * dst_aspect).round() as u32, src_h)
    } else {
        (src_w, (src_w as f32 / dst_aspect).round() as u32)
    };
    let crop_w = crop_w.clamp(1, src_w);
    let crop_h = crop_h.clamp(1, src_h);
    let offset_x = (src_w - crop_w) / 2;
    let offset_y = (src_h - crop_h) / 2;

    // Box-filter (area average) downscale: avoids the shimmering/aliasing of nearest sampling.
    let sw = src_w as usize;
    for y in 0..dst_h {
        let y0 = offset_y + (y * crop_h) / dst_h;
        let y1 = (offset_y + ((y + 1) * crop_h).div_ceil(dst_h)).clamp(y0 + 1, src_h);
        let row_dst = (y * dst_w) as usize * 4;
        for x in 0..dst_w {
            let x0 = offset_x + (x * crop_w) / dst_w;
            let x1 = (offset_x + ((x + 1) * crop_w).div_ceil(dst_w)).clamp(x0 + 1, src_w);
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for sy in y0..y1 {
                let base = sy as usize * sw * 4;
                for sx in x0..x1 {
                    let si = base + sx as usize * 4;
                    r += src[si] as u32;
                    g += src[si + 1] as u32;
                    b += src[si + 2] as u32;
                }
            }
            let n = (y1 - y0) * (x1 - x0);
            let di = row_dst + (x as usize) * 4;
            dst[di] = (r / n) as u8;
            dst[di + 1] = (g / n) as u8;
            dst[di + 2] = (b / n) as u8;
            dst[di + 3] = 255;
        }
    }
}
/// Applies a smooth elliptical face-mask vignette to an RGBA8888 buffer (corners become transparent).
pub fn apply_rgba_face_mask(rgba: &mut [u8], width: u32, height: u32) {
    if width == 0 || height == 0 {
        return;
    }
    let expected = (width as usize) * (height as usize) * 4;
    if rgba.len() < expected {
        return;
    }
    let cx = (width as f32 - 1.0) * 0.5;
    let cy = (height as f32 - 1.0) * 0.5;
    let rx = (width as f32 * 0.48).max(1.0);
    let ry = (height as f32 * 0.48).max(1.0);

    for y in 0..height {
        let dy = (y as f32 - cy) / ry;
        let dy2 = dy * dy;
        let row = (y * width) as usize * 4;
        for x in 0..width {
            let dx = (x as f32 - cx) / rx;
            let dist = (dx * dx + dy2).sqrt();
            let alpha = if dist <= 0.80 {
                255u8
            } else if dist >= 1.0 {
                0u8
            } else {
                let t = 1.0 - (dist - 0.80) / 0.20;
                (t * t * 255.0).round().clamp(0.0, 255.0) as u8
            };
            let idx = row + (x as usize) * 4;
            rgba[idx + 3] = alpha;
        }
    }
}

/// Live background webcam capture handle backed by `nokhwa` native OS APIs.
/// Produces downscaled RGBA8888 frames ready for Minecraft `DynamicTexture` upload.
pub struct CameraCapture {
    stop: Arc<AtomicBool>,
    face_mask: Arc<AtomicBool>,
    frame_seq: Arc<AtomicU64>,
    latest: Arc<Mutex<LatestFrame>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl CameraCapture {
    pub fn start(camera_idx: Option<usize>, target_w: u32, target_h: u32) -> Result<Self, String> {
        let target_w = target_w.clamp(64, 320);
        let target_h = target_h.clamp(64, 320);
        let stop = Arc::new(AtomicBool::new(false));
        let face_mask = Arc::new(AtomicBool::new(false));
        let frame_seq = Arc::new(AtomicU64::new(0));
        let latest = Arc::new(Mutex::new(LatestFrame::default()));

        let w_stop = stop.clone();
        let w_mask = face_mask.clone();
        let w_seq = frame_seq.clone();
        let w_latest = latest.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();

        let worker = thread::spawn(move || {
            if let Err(err) = run_camera_thread(
                camera_idx.unwrap_or(0),
                target_w,
                target_h,
                w_stop,
                w_mask,
                w_seq,
                w_latest,
                ready_tx.clone(),
            ) {
                let _ = ready_tx.send(Err(err));
            }
        });

        match ready_rx.recv_timeout(Duration::from_secs(4)) {
            Ok(Ok(())) => Ok(Self {
                stop,
                face_mask,
                frame_seq,
                latest,
                worker: Some(worker),
            }),
            Ok(Err(e)) => {
                stop.store(true, Ordering::Relaxed);
                let _ = worker.join();
                Err(e)
            }
            Err(_) => {
                stop.store(true, Ordering::Relaxed);
                let _ = worker.join();
                Err("Timed out opening camera".to_string())
            }
        }
    }

    pub fn set_face_mask(&self, enabled: bool) {
        self.face_mask.store(enabled, Ordering::Relaxed);
    }

    /// Copies the newest RGBA frame if `seq != last_seq`.
    /// Returns `Some((width, height, seq))` when a new frame was copied.
    pub fn poll_latest_rgba(&self, last_seq: u64, out_rgba: &mut [u8]) -> Option<(u32, u32, u64)> {
        if self.frame_seq.load(Ordering::Acquire) == last_seq {
            return None;
        }
        let guard = self.latest.lock();
        if guard.seq == last_seq || guard.rgba.is_empty() || out_rgba.len() < guard.rgba.len() {
            return None;
        }
        out_rgba[..guard.rgba.len()].copy_from_slice(&guard.rgba);
        Some((guard.width, guard.height, guard.seq))
    }
}

impl Drop for CameraCapture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_camera_thread(
    camera_idx: usize,
    target_w: u32,
    target_h: u32,
    stop: Arc<AtomicBool>,
    face_mask: Arc<AtomicBool>,
    frame_seq: Arc<AtomicU64>,
    latest: Arc<Mutex<LatestFrame>>,
    ready_tx: std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    // On Windows 10/11, prefer WinRT MediaCapture in SharedReadOnly mode so Discord,
    // OBS, and Minecraft can read the same physical webcam simultaneously.
    #[cfg(target_os = "windows")]
    {
        let preferred_name = list_camera_devices().into_iter().nth(camera_idx);
        match crate::win_shared_camera::run_shared_camera_loop(
            preferred_name.as_deref(),
            camera_idx,
            target_w,
            target_h,
            stop.clone(),
            face_mask.clone(),
            frame_seq.clone(),
            latest.clone(),
            &ready_tx,
        ) {
            Ok(()) => return Ok(()),
            Err(_) => {
                // Fall back to nokhwa below (e.g. legacy virtual camera without FrameServer).
            }
        }
    }

    let index = CameraIndex::Index(camera_idx as u32);
    // Try non-intrusive format first so we do not force a resolution change on shared devices.
    let passive = RequestedFormat::new::<RgbAFormat>(RequestedFormatType::None);

    let mut camera = Camera::new(index.clone(), passive)
        .or_else(|_| {
            let preferred =
                RequestedFormat::new::<RgbAFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
            Camera::new(index, preferred)
        })
        .map_err(|e| format!("Camera open error: {e}"))?;

    camera
        .open_stream()
        .map_err(|e| format!("Camera stream error: {e}"))?;

    let _ = ready_tx.send(Ok(()));

    let mut scratch = Vec::<u8>::with_capacity((target_w * target_h * 4) as usize);
    let mut seq = 0u64;
    let mut loop_started = std::time::Instant::now();

    while !stop.load(Ordering::Relaxed) {
        let frame = match camera.frame() {
            Ok(f) => f,
            Err(_) => {
                thread::sleep(Duration::from_millis(5));
                continue;
            }
        };
        let decoded = match frame.decode_image::<RgbAFormat>() {
            Ok(img) => img,
            Err(_) => {
                thread::sleep(Duration::from_millis(5));
                continue;
            }
        };

        let src_w = decoded.width();
        let src_h = decoded.height();
        let src_raw = decoded.as_raw();
        resize_rgba_cover(src_raw, src_w, src_h, target_w, target_h, &mut scratch);

        if face_mask.load(Ordering::Relaxed) {
            apply_rgba_face_mask(&mut scratch, target_w, target_h);
        }

        seq = seq.wrapping_add(1);
        {
            let mut guard = latest.lock();
            guard.width = target_w;
            guard.height = target_h;
            guard.seq = seq;
            std::mem::swap(&mut guard.rgba, &mut scratch);
        }
        frame_seq.store(seq, Ordering::Release);

        // Pace processing to ~30 fps: consumers need at most 30 fps, but USB cameras
        // often deliver 60-90 fps. Without this we box-filter every sensor frame and
        // burn a core for frames nobody reads (latest-frame slot is overwritten).
        let elapsed = loop_started.elapsed();
        let budget = Duration::from_millis(33);
        if elapsed < budget {
            thread::sleep(budget - elapsed);
        }
        loop_started = std::time::Instant::now();
    }

    let _ = camera.stop_stream();
    drop(camera);
    Ok(())
}
