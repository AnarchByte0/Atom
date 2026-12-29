//! Windows 10/11 FrameServer shared webcam capture via WinRT `MediaCapture`
//! (`MediaCaptureSharingMode::SharedReadOnly`), allowing Atom to read frames
//! concurrently alongside Discord, OBS, and other apps without taking an
//! exclusive hardware lock.

use crate::camera::{LatestFrame, apply_rgba_face_mask, resize_rgba_cover};
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapBufferAccessMode, BitmapPixelFormat, SoftwareBitmap,
};
use windows::Media::Capture::Frames::{
    MediaFrameArrivedEventArgs, MediaFrameReader, MediaFrameReaderAcquisitionMode,
    MediaFrameReaderStartStatus, MediaFrameSource, MediaFrameSourceGroup, MediaFrameSourceKind,
};
use windows::Media::Capture::{
    MediaCapture, MediaCaptureInitializationSettings, MediaCaptureMemoryPreference,
    MediaCaptureSharingMode, StreamingCaptureMode,
};
use windows::Media::MediaProperties::MediaEncodingSubtypes;
use windows::Win32::System::WinRT::{
    IMemoryBufferByteAccess, RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize,
};
use windows::core::Interface;

struct WinRtGuard {
    should_uninit: bool,
}

impl WinRtGuard {
    fn new() -> Result<Self, String> {
        // SAFETY: Called once at worker thread entry to initialize WinRT MTA on this thread.
        let hr = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        match hr {
            Ok(()) => Ok(Self {
                should_uninit: true,
            }),
            // RPC_E_CHANGED_MODE (0x80010106): thread already initialized with another apartment model.
            Err(e) if e.code().0 as u32 == 0x8001_0106 => Ok(Self {
                should_uninit: false,
            }),
            Err(e) => Err(format!("RoInitialize failed: {e}")),
        }
    }
}

impl Drop for WinRtGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: Balanced with the successful `RoInitialize` call on this same thread.
            unsafe {
                RoUninitialize();
            }
        }
    }
}

struct SharedSession {
    capture: MediaCapture,
    reader: MediaFrameReader,
    frame_arrived_token: Option<i64>,
    frame_ready: Arc<AtomicBool>,
    arrived_count: Arc<AtomicU64>,
}

impl SharedSession {
    fn close(self) {
        if let Some(tok) = self.frame_arrived_token {
            let _ = self.reader.RemoveFrameArrived(tok);
        }
        if let Ok(op) = self.reader.StopAsync() {
            let _ = op.join();
        }
        let _ = self.reader.Close();
        let _ = self.capture.Close();
    }
}

fn select_source_group(
    preferred_name: Option<&str>,
    camera_idx: usize,
) -> Result<MediaFrameSourceGroup, String> {
    let groups = MediaFrameSourceGroup::FindAllAsync()
        .map_err(|e| format!("FindAllAsync error: {e}"))?
        .join()
        .map_err(|e| format!("FindAllAsync join error: {e}"))?;

    let count = groups
        .Size()
        .map_err(|e| format!("Group Size error: {e}"))?;
    if count == 0 {
        return Err("No MediaFrameSourceGroup cameras found".to_string());
    }

    if let Some(target) = preferred_name {
        let target_lc = target.to_lowercase();
        for i in 0..count {
            if let Ok(g) = groups.GetAt(i)
                && let Ok(name) = g.DisplayName()
                && name.to_string().to_lowercase() == target_lc
            {
                return Ok(g);
            }
        }
        // Loose substring match as a fallback if OS decorations differ slightly.
        for i in 0..count {
            if let Ok(g) = groups.GetAt(i)
                && let Ok(name) = g.DisplayName()
            {
                let n = name.to_string().to_lowercase();
                if n.contains(&target_lc) || target_lc.contains(&n) {
                    return Ok(g);
                }
            }
        }
    }

    let idx = if (camera_idx as u32) < count {
        camera_idx as u32
    } else {
        0
    };
    groups
        .GetAt(idx)
        .map_err(|e| format!("Group GetAt({idx}) error: {e}"))
}

fn find_color_source(capture: &MediaCapture) -> Result<MediaFrameSource, String> {
    let sources = capture
        .FrameSources()
        .map_err(|e| format!("FrameSources error: {e}"))?;

    let mut fallback: Option<MediaFrameSource> = None;
    for pair in &sources {
        let Ok(src) = pair.Value() else {
            continue;
        };
        if fallback.is_none() {
            fallback = Some(src.clone());
        }
        if let Ok(info) = src.Info()
            && info.SourceKind() == Ok(MediaFrameSourceKind::Color)
        {
            return Ok(src);
        }
    }
    fallback.ok_or_else(|| "No video frame source available".to_string())
}

fn open_shared_session(
    preferred_name: Option<&str>,
    camera_idx: usize,
    sharing_mode: MediaCaptureSharingMode,
) -> Result<SharedSession, String> {
    let group = select_source_group(preferred_name, camera_idx)?;
    let group_name = group
        .DisplayName()
        .map(|s| s.to_string())
        .unwrap_or_else(|_| "unknown".to_string());

    let settings = MediaCaptureInitializationSettings::new()
        .map_err(|e| format!("Settings new error: {e}"))?;
    settings
        .SetSourceGroup(&group)
        .map_err(|e| format!("SetSourceGroup error: {e}"))?;
    settings
        .SetSharingMode(sharing_mode)
        .map_err(|e| format!("SetSharingMode error: {e}"))?;
    settings
        .SetMemoryPreference(MediaCaptureMemoryPreference::Cpu)
        .map_err(|e| format!("SetMemoryPreference error: {e}"))?;
    settings
        .SetStreamingCaptureMode(StreamingCaptureMode::Video)
        .map_err(|e| format!("SetStreamingCaptureMode error: {e}"))?;

    let capture = MediaCapture::new().map_err(|e| format!("MediaCapture new error: {e}"))?;
    capture
        .InitializeWithSettingsAsync(&settings)
        .map_err(|e| format!("InitializeWithSettingsAsync error: {e}"))?
        .join()
        .map_err(|e| format!("MediaCapture init failed ({sharing_mode:?}): {e}"))?;

    let source = find_color_source(&capture)?;

    // In SharedReadOnly mode, do NOT force a subtype change first — accept the format
    // already streamed by Discord/OBS so Windows FrameServer delivers frames immediately.
    let subtype = MediaEncodingSubtypes::Bgra8().ok();
    let reader = capture
        .CreateFrameReaderAsync(&source)
        .and_then(|op| op.join())
        .or_else(|_| match subtype {
            Some(st) => capture
                .CreateFrameReaderWithSubtypeAsync(&source, &st)
                .and_then(|op| op.join()),
            None => Err(windows::core::Error::empty()),
        })
        .map_err(|e| format!("CreateFrameReader error: {e}"))?;

    let _ = reader.SetAcquisitionMode(MediaFrameReaderAcquisitionMode::Realtime);

    let frame_ready = Arc::new(AtomicBool::new(false));
    let arrived_count = Arc::new(AtomicU64::new(0));
    let flag_for_cb = frame_ready.clone();
    let count_for_cb = arrived_count.clone();
    let token = reader
        .FrameArrived(&TypedEventHandler::<
            MediaFrameReader,
            MediaFrameArrivedEventArgs,
        >::new(move |_sender, _args| {
            count_for_cb.fetch_add(1, Ordering::Relaxed);
            flag_for_cb.store(true, Ordering::Release);
            Ok(())
        }))
        .ok();

    let status = reader
        .StartAsync()
        .map_err(|e| format!("Reader StartAsync error: {e}"))?
        .join()
        .map_err(|e| format!("Reader StartAsync join error: {e}"))?;

    if status != MediaFrameReaderStartStatus::Success {
        if let Some(tok) = token {
            let _ = reader.RemoveFrameArrived(tok);
        }
        let _ = reader.Close();
        let _ = capture.Close();
        return Err(format!("MediaFrameReader start status: {status:?}"));
    }

    eprintln!("[AtomCamera] WinRT opened: {group_name} mode={sharing_mode:?}");

    Ok(SharedSession {
        capture,
        reader,
        frame_arrived_token: token,
        frame_ready,
        arrived_count,
    })
}

fn open_best_session(preferred_name: Option<&str>, camera_idx: usize) -> Result<SharedSession, String> {
    if let Ok(shared) = open_shared_session(
        preferred_name,
        camera_idx,
        MediaCaptureSharingMode::SharedReadOnly,
    ) {
        return Ok(shared);
    }
    open_shared_session(
        preferred_name,
        camera_idx,
        MediaCaptureSharingMode::ExclusiveControl,
    )
}

fn copy_bitmap_to_rgba(
    bitmap: &SoftwareBitmap,
    tight_rgba: &mut Vec<u8>,
    logged_fmt: &mut bool,
) -> Option<(u32, u32)> {
    let pixel_format = bitmap.BitmapPixelFormat().ok()?;
    let (src_bmp_owned, swap_bgra) = if pixel_format == BitmapPixelFormat::Rgba8 {
        (None, false)
    } else if pixel_format == BitmapPixelFormat::Bgra8 {
        (None, true)
    } else {
        match SoftwareBitmap::ConvertWithAlpha(
            bitmap,
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Ignore,
        ) {
            Ok(converted) => (Some(converted), true),
            Err(e) => {
                if !*logged_fmt {
                    *logged_fmt = true;
                    eprintln!(
                        "[AtomCamera] ConvertWithAlpha failed for format={pixel_format:?}: {e}"
                    );
                }
                return None;
            }
        }
    };
    if !*logged_fmt {
        *logged_fmt = true;
        eprintln!("[AtomCamera] First frame pixel format={pixel_format:?} swap_bgra={swap_bgra}");
    }
    let src_bmp = src_bmp_owned.as_ref().unwrap_or(bitmap);

    let buffer = src_bmp.LockBuffer(BitmapBufferAccessMode::Read).ok()?;
    let plane = buffer.GetPlaneDescription(0).ok()?;
    let w = plane.Width.max(0) as u32;
    let h = plane.Height.max(0) as u32;
    let stride = plane.Stride.max(0) as usize;
    let start = plane.StartIndex.max(0) as usize;
    if w == 0 || h == 0 || stride < (w as usize) * 4 {
        let _ = buffer.Close();
        return None;
    }

    let reference = buffer.CreateReference().ok()?;
    let byte_access: IMemoryBufferByteAccess = reference.cast().ok()?;

    let mut data_ptr: *mut u8 = std::ptr::null_mut();
    let mut capacity: u32 = 0;
    // SAFETY: `reference` stays alive for the duration of this scope while `buffer` is locked.
    unsafe {
        if byte_access.GetBuffer(&mut data_ptr, &mut capacity).is_err() || data_ptr.is_null() {
            let _ = buffer.Close();
            return None;
        }
        let needed_src = start + (h as usize - 1) * stride + (w as usize) * 4;
        if (capacity as usize) < needed_src {
            let _ = buffer.Close();
            return None;
        }
        let slice = std::slice::from_raw_parts(data_ptr, capacity as usize);
        let row_bytes = (w as usize) * 4;
        tight_rgba.resize(row_bytes * h as usize, 0);
        for y in 0..h as usize {
            let src_off = start + y * stride;
            let dst_off = y * row_bytes;
            tight_rgba[dst_off..dst_off + row_bytes]
                .copy_from_slice(&slice[src_off..src_off + row_bytes]);
            if swap_bgra {
                for px in tight_rgba[dst_off..dst_off + row_bytes].as_chunks_mut::<4>().0 {
                    px.swap(0, 2);
                    px[3] = 255;
                }
            }
        }
    }

    let _ = reference.Close();
    let _ = buffer.Close();
    Some((w, h))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_shared_camera_loop(
    preferred_name: Option<&str>,
    camera_idx: usize,
    target_w: u32,
    target_h: u32,
    stop: Arc<AtomicBool>,
    face_mask: Arc<AtomicBool>,
    frame_seq: Arc<AtomicU64>,
    latest: Arc<Mutex<LatestFrame>>,
    ready_tx: &std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    let _winrt = WinRtGuard::new()?;
    let mut session = open_shared_session(
        preferred_name,
        camera_idx,
        MediaCaptureSharingMode::SharedReadOnly,
    )
    .ok();

    // Wait briefly to see if SharedReadOnly delivers frames (e.g. when Windows 11 Multi-App
    // Camera is enabled or another app is streaming through FrameServer).
    if let Some(ref active) = session {
        let probe_start = Instant::now();
        let mut saw_frame = false;
        while !stop.load(Ordering::Relaxed) && probe_start.elapsed() < Duration::from_millis(1200) {
            if active.arrived_count.load(Ordering::Relaxed) > 0 {
                saw_frame = true;
                break;
            }
            if let Ok(fr) = active.reader.TryAcquireLatestFrame() {
                let _ = fr.Close();
                saw_frame = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        if stop.load(Ordering::Relaxed) {
            if let Some(old) = session.take() {
                old.close();
            }
            return Ok(());
        }
        if !saw_frame {
            eprintln!("[AtomCamera] SharedReadOnly got 0 frames in 1.2s; trying ExclusiveControl fallback");
            if let Some(old) = session.take() {
                old.close();
            }
            match open_shared_session(
                preferred_name,
                camera_idx,
                MediaCaptureSharingMode::ExclusiveControl,
            ) {
                Ok(ex) => session = Some(ex),
                Err(_) => {
                    // Camera is exclusively held by another app (e.g. Discord/OBS while Multi-App Camera is OFF).
                    // Keep retrying in SharedReadOnly so we come live automatically once released/shared.
                    eprintln!("[AtomCamera] Camera busy in another app; staying in SharedReadOnly standby");
                    session = open_shared_session(
                        preferred_name,
                        camera_idx,
                        MediaCaptureSharingMode::SharedReadOnly,
                    )
                    .ok();
                }
            }
        }
    } else {
        session = Some(open_shared_session(
            preferred_name,
            camera_idx,
            MediaCaptureSharingMode::ExclusiveControl,
        )?);
    }

    // Confirm reader is live (or in standby) before declaring ready.
    let _ = ready_tx.send(Ok(()));

    let mut tight_rgba = Vec::<u8>::new();
    let mut scratch = Vec::<u8>::with_capacity((target_w * target_h * 4) as usize);
    let mut seq = 0u64;
    let mut logged_fmt = false;
    let mut last_frame_at = Instant::now();

    while !stop.load(Ordering::Relaxed) {
        let mut got_frame = false;

        if let Some(ref active) = session {
            let arrived = active.frame_ready.swap(false, Ordering::AcqRel);
            if last_frame_at.elapsed() >= Duration::from_millis(30)
                && (arrived || last_frame_at.elapsed() >= Duration::from_millis(33))
            {
                match active.reader.TryAcquireLatestFrame() {
                    Ok(frame_ref) => {
                        if let Ok(video_frame) = frame_ref.VideoMediaFrame() {
                            let bmp_opt = video_frame.SoftwareBitmap().ok().or_else(|| {
                                video_frame.Direct3DSurface().ok().and_then(|surf| {
                                    SoftwareBitmap::CreateCopyFromSurfaceAsync(&surf)
                                        .and_then(|op| op.join())
                                        .ok()
                                })
                            });
                            if let Some(bitmap) = bmp_opt {
                                if let Some((src_w, src_h)) =
                                    copy_bitmap_to_rgba(&bitmap, &mut tight_rgba, &mut logged_fmt)
                                {
                                    resize_rgba_cover(
                                        &tight_rgba,
                                        src_w,
                                        src_h,
                                        target_w,
                                        target_h,
                                        &mut scratch,
                                    );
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
                                    last_frame_at = Instant::now();
                                    got_frame = true;
                                }
                            } else if !logged_fmt {
                                logged_fmt = true;
                                eprintln!(
                                    "[AtomCamera] Frame arrived but both SoftwareBitmap and Direct3DSurface unavailable (sb={:?}, d3d={:?})",
                                    video_frame.SoftwareBitmap().err(),
                                    video_frame.Direct3DSurface().err()
                                );
                            }
                        }
                        let _ = frame_ref.Close();
                    }
                    Err(e) => {
                        if arrived && !logged_fmt {
                            logged_fmt = true;
                            eprintln!("[AtomCamera] TryAcquireLatestFrame failed after FrameArrived: {e}");
                        }
                    }
                }
            }
        }

        // Hot-reconnect if another app (OBS/Discord) renegotiated or restarted the camera.
        // The no-frames window is 10 s (virtual cameras such as Iriun/OBS Virtual Cam
        // can stall for several seconds during renegotiation) and failed reopen
        // attempts are paced by a 2 s sleep instead of resetting last_frame_at, which
        // previously spun an endless close -> open -> close cycle every ~3 s.
        if session.is_none() || (!got_frame && last_frame_at.elapsed() >= Duration::from_secs(10)) {
            if let Some(old) = session.take() {
                eprintln!(
                    "[AtomCamera] Closing camera session after {:?} without frames; reopening",
                    last_frame_at.elapsed()
                );
                old.close();
            }
            if stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            match open_best_session(preferred_name, camera_idx) {
                Ok(new_session) => {
                    session = Some(new_session);
                    // A freshly opened session gets the full 10 s frame window.
                    last_frame_at = Instant::now();
                    eprintln!("[AtomCamera] Camera session reopened; waiting for frames");
                    continue;
                }
                Err(e) => {
                    eprintln!("[AtomCamera] Camera reopen failed: {e}; retrying in 2s");
                    thread::sleep(Duration::from_secs(2));
                    // Intentionally do NOT reset last_frame_at here: the 2 s sleep
                    // paces retries, and once a session opens it still gets its
                    // full no-frames window before the next reopen cycle.
                    continue;
                }
            }
        }

        thread::sleep(Duration::from_millis(if got_frame { 33 } else { 10 }));
    }

    if let Some(old) = session.take() {
        eprintln!(
            "[AtomCamera] Closing SharedReadOnly session: arrived_count={}, decoded_seq={seq}",
            old.arrived_count.load(Ordering::Relaxed)
        );
        old.close();
    }
    Ok(())
}
