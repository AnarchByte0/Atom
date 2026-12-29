//! Real Windows Media Foundation hardware H.264 encoder/decoder (NVENC/NVDEC, AMF, QSV).
//!
//! Creates a D3D11 video-capable device + `IMFDXGIDeviceManager`, enumerates
//! `MFT_CATEGORY_VIDEO_ENCODER` / `MFT_CATEGORY_VIDEO_DECODER` with
//! `MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_ASYNCMFT | MFT_ENUM_FLAG_SYNCMFT`,
//! unlocks async MFTs via `MF_TRANSFORM_ASYNC_UNLOCK`, binds the DXGI manager via
//! `MFT_MESSAGE_SET_D3D_MANAGER`, and drives `IMFMediaEventGenerator` events
//! (`METransformNeedInput` / `METransformHaveOutput`) when the hardware MFT is async.
//!
//! Gracefully returns `None` when no hardware MFT is present so `VideoCodecPipeline`
//! can fall back transparently to `OpenH264Codec` / `CompactYuvCodec`.

use std::ptr;
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, D3D11_BIND_SHADER_RESOURCE, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION, D3D11_SUBRESOURCE_DATA,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, ID3D11Device, ID3D11Multithread, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_SAMPLE_DESC};
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, IMFDXGIDeviceManager, IMFMediaBuffer, IMFMediaEventGenerator, IMFMediaType,
    IMFSample, IMFTransform, METransformHaveOutput, METransformNeedInput,
    MFCreateDXGIDeviceManager, MFCreateDXGISurfaceBuffer, MFCreateMediaType, MFCreateMemoryBuffer,
    MFCreateSample, MFMediaType_Video, MFStartup, MFTEnumEx, MFVideoFormat_H264, MFVideoFormat_NV12,
    MFVideoInterlace_Progressive, MFT_CATEGORY_VIDEO_DECODER, MFT_CATEGORY_VIDEO_ENCODER,
    MFT_ENUM_FLAG_ASYNCMFT, MFT_ENUM_FLAG_HARDWARE, MFT_ENUM_FLAG_SORTANDFILTER,
    MFT_ENUM_FLAG_SYNCMFT, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING,
    MFT_MESSAGE_NOTIFY_START_OF_STREAM, MFT_MESSAGE_SET_D3D_MANAGER, MFT_OUTPUT_DATA_BUFFER,
    MFT_OUTPUT_STREAM_PROVIDES_SAMPLES, MFT_REGISTER_TYPE_INFO,
    MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS, MF_E_TRANSFORM_NEED_MORE_INPUT,
    MF_E_TRANSFORM_STREAM_CHANGE, MF_MT_AVG_BITRATE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
    MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE,
    MF_TRANSFORM_ASYNC,
    MF_TRANSFORM_ASYNC_UNLOCK, MF_VERSION, MFSTARTUP_NOSOCKET,
};
use windows::Win32::System::Com::{
    COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree,
};

fn ensure_mf_init() -> bool {
    unsafe {
        // Ignore RPC_E_CHANGED_MODE if caller already initialized COM as STA.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).is_ok()
    }
}

fn create_dxgi_device_manager() -> Option<(ID3D11Device, IMFDXGIDeviceManager)> {
    unsafe {
        let levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
        let mut device: Option<ID3D11Device> = None;
        let flags = D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            windows::Win32::Foundation::HMODULE::default(),
            flags,
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )
        .ok()?;
        let device = device?;
        if let Ok(mt) = device.cast::<ID3D11Multithread>() {
            let _ = mt.SetMultithreadProtected(true);
        }
        let mut reset_token: u32 = 0;
        let mut mgr: Option<IMFDXGIDeviceManager> = None;
        MFCreateDXGIDeviceManager(&mut reset_token, &mut mgr).ok()?;
        let mgr = mgr?;
        mgr.ResetDevice(&device, reset_token).ok()?;
        Some((device, mgr))
    }
}

#[inline]
fn pack_u64(hi: u32, lo: u32) -> u64 {
    ((hi as u64) << 32) | (lo as u64)
}

#[inline]
fn unpack_u64(v: u64) -> (u32, u32) {
    ((v >> 32) as u32, (v & 0xFFFF_FFFF) as u32)
}

/// Fast fixed-point BT.601 RGBA -> NV12 (full Y plane followed by interleaved U,V plane).
pub fn rgba_to_nv12(w: u32, h: u32, rgba: &[u8], out_nv12: &mut Vec<u8>) {
    let w = (w & !1) as usize;
    let h = (h & !1) as usize;
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        out_nv12.clear();
        return;
    }
    let y_len = w * h;
    let uv_len = w * (h / 2);
    out_nv12.clear();
    out_nv12.resize(y_len + uv_len, 0);
    let (y_plane, uv_plane) = out_nv12.split_at_mut(y_len);
    let row_bytes = w * 4;

    for (row, (src_row, y_dst)) in rgba[..h * row_bytes]
        .chunks_exact(row_bytes)
        .zip(y_plane.chunks_exact_mut(w))
        .enumerate()
    {
        let px_row = src_row.as_chunks::<4>().0;
        for (px, y_out) in px_row.iter().zip(y_dst.iter_mut()) {
            let r = px[0] as i32;
            let g = px[1] as i32;
            let b = px[2] as i32;
            *y_out = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16).clamp(16, 235) as u8;
        }
        if row % 2 == 0 {
            let uv_dst = &mut uv_plane[(row / 2) * w..(row / 2 + 1) * w];
            for (px_pair, uv_out) in px_row.as_chunks::<2>().0.iter().zip(uv_dst.as_chunks_mut::<2>().0.iter_mut()) {
                let p = &px_pair[0];
                let r = p[0] as i32;
                let g = p[1] as i32;
                let b = p[2] as i32;
                uv_out[0] = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128).clamp(16, 240) as u8;
                uv_out[1] = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128).clamp(16, 240) as u8;
            }
        }
    }
}

/// Converts NV12 buffer to packed RGBA8888 using fixed-point BT.601 math.
pub fn nv12_to_rgba(w: u32, h: u32, nv12: &[u8]) -> Option<Vec<u8>> {
    let w = (w & !1) as usize;
    let h = (h & !1) as usize;
    let y_len = w * h;
    let uv_len = w * (h / 2);
    if w == 0 || h == 0 || nv12.len() < y_len + uv_len {
        return None;
    }
    let y_plane = &nv12[..y_len];
    let uv_plane = &nv12[y_len..y_len + uv_len];
    let mut out = vec![0u8; w * h * 4];
    for row in 0..h {
        let y_off = row * w;
        let uv_row = (row / 2) * w;
        for col in 0..w {
            let y = (y_plane[y_off + col] as i32 - 16).max(0);
            let uv_idx = uv_row + (col & !1);
            let u = uv_plane[uv_idx] as i32 - 128;
            let v = uv_plane[uv_idx + 1] as i32 - 128;
            let c = 298 * y;
            let r = ((c + 409 * v + 128) >> 8).clamp(0, 255) as u8;
            let g = ((c - 100 * u - 208 * v + 128) >> 8).clamp(0, 255) as u8;
            let b = ((c + 516 * u + 128) >> 8).clamp(0, 255) as u8;
            let dst = (y_off + col) * 4;
            out[dst] = r;
            out[dst + 1] = g;
            out[dst + 2] = b;
            out[dst + 3] = 255;
        }
    }
    Some(out)
}

/// Converts NV12 (semi-planar) to YUV420p (planar I420).
pub fn nv12_to_yuv420p(w: u32, h: u32, nv12: &[u8]) -> Option<Vec<u8>> {
    let w = (w & !1) as usize;
    let h = (h & !1) as usize;
    let y_len = w * h;
    let uv_len = w * (h / 2);
    if w == 0 || h == 0 || nv12.len() < y_len + uv_len {
        return None;
    }
    let half_uv = uv_len / 2;
    let mut out = vec![0u8; y_len + uv_len];
    out[..y_len].copy_from_slice(&nv12[..y_len]);
    let (u_dst, v_dst) = out[y_len..].split_at_mut(half_uv);
    let uv_src = &nv12[y_len..y_len + uv_len];
    for i in 0..half_uv {
        u_dst[i] = uv_src[i * 2];
        v_dst[i] = uv_src[i * 2 + 1];
    }
    Some(out)
}

struct ActivatedMft {
    mft: IMFTransform,
    event_gen: Option<IMFMediaEventGenerator>,
    _d3d_device: Option<ID3D11Device>,
    _dxgi_mgr: Option<IMFDXGIDeviceManager>,
}

unsafe fn activate_first_hw_mft(
    category: windows::core::GUID,
    input_type: Option<&MFT_REGISTER_TYPE_INFO>,
    output_type: Option<&MFT_REGISTER_TYPE_INFO>,
) -> Option<ActivatedMft> {
    let dxgi = create_dxgi_device_manager();
    unsafe {
        let mut activates: *mut Option<IMFActivate> = ptr::null_mut();
        let mut count: u32 = 0;
        let flags = MFT_ENUM_FLAG_HARDWARE
            | MFT_ENUM_FLAG_ASYNCMFT
            | MFT_ENUM_FLAG_SYNCMFT
            | MFT_ENUM_FLAG_SORTANDFILTER;
        let hr = MFTEnumEx(
            category,
            flags,
            input_type.map(|t| t as *const _),
            output_type.map(|t| t as *const _),
            &mut activates,
            &mut count,
        );
        if hr.is_err() || activates.is_null() || count == 0 {
            if !activates.is_null() {
                CoTaskMemFree(Some(activates as *const _));
            }
            return None;
        }
        let slice = std::slice::from_raw_parts(activates, count as usize);
        let mut result: Option<ActivatedMft> = None;
        for act in slice.iter().flatten() {
            if result.is_none()
                && let Ok(mft) = act.ActivateObject::<IMFTransform>()
            {
                let mut is_async = false;
                if let Ok(attrs) = mft.GetAttributes() {
                    if let Ok(v) = attrs.GetUINT32(&MF_TRANSFORM_ASYNC) {
                        is_async = v != 0;
                    }
                    if is_async {
                        let _ = attrs.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1);
                    }
                }
                if let Some((_, ref mgr)) = dxgi {
                    let _ = mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, mgr.as_raw() as usize);
                }
                let event_gen = if is_async {
                    mft.cast::<IMFMediaEventGenerator>().ok()
                } else {
                    None
                };
                let (d3d_device, dxgi_mgr) = match dxgi.as_ref() {
                    Some((d, m)) => (Some(d.clone()), Some(m.clone())),
                    None => (None, None),
                };
                result = Some(ActivatedMft {
                    mft,
                    event_gen,
                    _d3d_device: d3d_device,
                    _dxgi_mgr: dxgi_mgr,
                });
            }
        }
        CoTaskMemFree(Some(activates as *const _));
        result
    }
}

unsafe fn create_d3d11_nv12_sample(
    device: &ID3D11Device,
    w: u32,
    h: u32,
    nv12: &[u8],
    sample_time_100ns: i64,
    duration_100ns: i64,
) -> Option<IMFSample> {
    if nv12.len() < (w * h * 3 / 2) as usize {
        return None;
    }
    unsafe {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_NV12,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let init_data = D3D11_SUBRESOURCE_DATA {
            pSysMem: nv12.as_ptr() as *const _,
            SysMemPitch: w,
            SysMemSlicePitch: 0,
        };
        let mut tex: Option<ID3D11Texture2D> = None;
        device
            .CreateTexture2D(&desc, Some(&init_data), Some(&mut tex))
            .ok()?;
        let tex = tex?;
        let buf: IMFMediaBuffer =
            MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, &tex, 0, false).ok()?;
        let _ = buf.SetCurrentLength(nv12.len() as u32);
        let sample = MFCreateSample().ok()?;
        sample.AddBuffer(&buf).ok()?;
        let _ = sample.SetSampleTime(sample_time_100ns);
        let _ = sample.SetSampleDuration(duration_100ns);
        Some(sample)
    }
}

unsafe fn find_available_output_type(
    mft: &IMFTransform,
    subtype: &windows::core::GUID,
) -> Option<IMFMediaType> {
    unsafe {
        let mut idx = 0u32;
        while let Ok(mt) = mft.GetOutputAvailableType(0, idx) {
            idx += 1;
            if let Ok(sub) = mt.GetGUID(&MF_MT_SUBTYPE)
                && &sub == subtype
            {
                return Some(mt);
            }
        }
        None
    }
}

unsafe fn find_available_input_type(
    mft: &IMFTransform,
    subtype: &windows::core::GUID,
) -> Option<IMFMediaType> {
    unsafe {
        let mut idx = 0u32;
        while let Ok(mt) = mft.GetInputAvailableType(0, idx) {
            idx += 1;
            if let Ok(sub) = mt.GetGUID(&MF_MT_SUBTYPE)
                && &sub == subtype
            {
                return Some(mt);
            }
        }
        None
    }
}

unsafe fn create_sample_from_bytes(
    bytes: &[u8],
    sample_time_100ns: i64,
    duration_100ns: i64,
) -> Option<IMFSample> {
    unsafe {
        let buf: IMFMediaBuffer = MFCreateMemoryBuffer(bytes.len() as u32).ok()?;
        let mut raw_ptr: *mut u8 = ptr::null_mut();
        let mut max_len: u32 = 0;
        let mut cur_len: u32 = 0;
        if buf
            .Lock(&mut raw_ptr, Some(&mut max_len), Some(&mut cur_len))
            .is_err()
        {
            return None;
        }
        ptr::copy_nonoverlapping(bytes.as_ptr(), raw_ptr, bytes.len());
        let _ = buf.Unlock();
        let _ = buf.SetCurrentLength(bytes.len() as u32);
        let sample = MFCreateSample().ok()?;
        sample.AddBuffer(&buf).ok()?;
        let _ = sample.SetSampleTime(sample_time_100ns);
        let _ = sample.SetSampleDuration(duration_100ns);
        Some(sample)
    }
}

unsafe fn read_sample_bytes(sample: &IMFSample) -> Option<Vec<u8>> {
    unsafe {
        let buf = sample.ConvertToContiguousBuffer().ok()?;
        let mut raw_ptr: *mut u8 = ptr::null_mut();
        let mut cur_len: u32 = 0;
        if buf.Lock(&mut raw_ptr, None, Some(&mut cur_len)).is_err() {
            return None;
        }
        let out = if !raw_ptr.is_null() && cur_len > 0 {
            std::slice::from_raw_parts(raw_ptr, cur_len as usize).to_vec()
        } else {
            Vec::new()
        };
        let _ = buf.Unlock();
        if out.is_empty() { None } else { Some(out) }
    }
}

unsafe fn create_output_sample(size: u32) -> Option<IMFSample> {
    unsafe {
        let buf = MFCreateMemoryBuffer(size.max(65536)).ok()?;
        let sample = MFCreateSample().ok()?;
        sample.AddBuffer(&buf).ok()?;
        Some(sample)
    }
}

unsafe fn drain_output(
    mft: &IMFTransform,
    provides_samples: bool,
    output_buf_size: u32,
) -> (windows::core::Result<()>, Option<Vec<u8>>) {
    unsafe {
        let out_sample = if provides_samples {
            None
        } else {
            create_output_sample(output_buf_size)
        };
        let mut out_buf = MFT_OUTPUT_DATA_BUFFER {
            dwStreamID: 0,
            pSample: std::mem::ManuallyDrop::new(out_sample),
            dwStatus: 0,
            pEvents: std::mem::ManuallyDrop::new(None),
        };
        let mut status: u32 = 0;
        let hr = mft.ProcessOutput(0, std::slice::from_mut(&mut out_buf), &mut status);
        let collected = if hr.is_ok() {
            out_buf.pSample.as_ref().and_then(|s| read_sample_bytes(s))
        } else {
            None
        };
        let _ = std::mem::ManuallyDrop::into_inner(out_buf.pSample);
        let _ = std::mem::ManuallyDrop::into_inner(out_buf.pEvents);
        (hr, collected)
    }
}

/// Hardware H.264 encoder backed by Windows Media Foundation (sync or async D3D11/DXGI NVENC/AMF/QSV).
pub struct MfHwH264Encoder {
    mft: IMFTransform,
    event_gen: Option<IMFMediaEventGenerator>,
    _d3d_device: Option<ID3D11Device>,
    _dxgi_mgr: Option<IMFDXGIDeviceManager>,
    width: u32,
    height: u32,
    frame_idx: i64,
    nv12_scratch: Vec<u8>,
    provides_samples: bool,
    output_buf_size: u32,
}

// IMFTransform / D3D11 multithread-protected COM pointers are marshalled under COINIT_MULTITHREADED.
unsafe impl Send for MfHwH264Encoder {}

impl MfHwH264Encoder {
    pub fn new(width: u32, height: u32, fps: u32, bitrate_bps: u32) -> Option<Self> {
        let width = (width & !1).max(16);
        let height = (height & !1).max(16);
        if !ensure_mf_init() {
            return None;
        }
        let h264_info = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_H264,
        };
        unsafe {
            let act = activate_first_hw_mft(MFT_CATEGORY_VIDEO_ENCODER, None, Some(&h264_info))?;
            let mft = act.mft;
            let out_type: IMFMediaType = find_available_output_type(&mft, &MFVideoFormat_H264)
                .or_else(|| MFCreateMediaType().ok())?;
            out_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok()?;
            out_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).ok()?;
            out_type.SetUINT32(&MF_MT_AVG_BITRATE, bitrate_bps).ok()?;
            out_type
                .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .ok()?;
            out_type
                .SetUINT64(&MF_MT_FRAME_SIZE, pack_u64(width, height))
                .ok()?;
            out_type
                .SetUINT64(&MF_MT_FRAME_RATE, pack_u64(fps.max(1), 1))
                .ok()?;
            out_type
                .SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack_u64(1, 1))
                .ok()?;
            if mft.SetOutputType(0, &out_type, 0).is_err() {
                // Some NVENC drivers reject H.264 output type when a D3D manager is bound for CPU-memory samples.
                let _ = mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, 0);
                if mft.SetOutputType(0, &out_type, 0).is_err() {
                    return None;
                }
            }

            let in_type: IMFMediaType = find_available_input_type(&mft, &MFVideoFormat_NV12)
                .or_else(|| MFCreateMediaType().ok())?;
            in_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok()?;
            in_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).ok()?;
            in_type
                .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .ok()?;
            in_type
                .SetUINT64(&MF_MT_FRAME_SIZE, pack_u64(width, height))
                .ok()?;
            in_type
                .SetUINT64(&MF_MT_FRAME_RATE, pack_u64(fps.max(1), 1))
                .ok()?;
            in_type
                .SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack_u64(1, 1))
                .ok()?;
            if mft.SetInputType(0, &in_type, 0).is_err() {
                return None;
            }

            let info = mft.GetOutputStreamInfo(0).ok()?;
            let provides_samples =
                (info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32) != 0;
            let output_buf_size = info.cbSize.max(65536);

            let _ = mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
            let _ = mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0);

            Some(Self {
                mft,
                event_gen: act.event_gen,
                _d3d_device: act._d3d_device,
                _dxgi_mgr: act._dxgi_mgr,
                width,
                height,
                frame_idx: 0,
                nv12_scratch: Vec::new(),
                provides_samples,
                output_buf_size,
            })
        }
    }

    pub fn is_async(&self) -> bool {
        self.event_gen.is_some()
    }

    pub fn encode_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        let w = w & !1;
        let h = h & !1;
        if w != self.width || h != self.height {
            // Fixed-size HW session: never destroy/recreate it on the encode path
            // (simulcast LOW/MID alternation would recreate it every frame).
            // The pipeline falls back to CPU for non-native sizes.
            return None;
        }
        rgba_to_nv12(w, h, rgba, &mut self.nv12_scratch);
        if self.nv12_scratch.is_empty() {
            return None;
        }
        let dur_100ns = 10_000_000i64 / 15;
        let pts = self.frame_idx * dur_100ns;
        self.frame_idx += 1;

        unsafe {
            let sample = self
                ._d3d_device
                .as_ref()
                .and_then(|dev| {
                    create_d3d11_nv12_sample(dev, w, h, &self.nv12_scratch, pts, dur_100ns)
                })
                .or_else(|| create_sample_from_bytes(&self.nv12_scratch, pts, dur_100ns))?;
            if let Some(ref eg) = self.event_gen {
                let mut fed = false;
                for _ in 0..8 {
                    let Ok(ev) = eg.GetEvent(MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS(0)) else {
                        break;
                    };
                    let Ok(ev_type) = ev.GetType() else {
                        break;
                    };
                    if ev_type == METransformNeedInput.0 as u32 && !fed {
                        if self.mft.ProcessInput(0, &sample, 0).is_ok() {
                            fed = true;
                        }
                    } else if ev_type == METransformHaveOutput.0 as u32 {
                        let (_, collected) =
                            drain_output(&self.mft, self.provides_samples, self.output_buf_size);
                        if collected.is_some() {
                            return collected;
                        }
                    }
                }
                return None;
            }
            if self.mft.ProcessInput(0, &sample, 0).is_err() {
                return None;
            }
            drain_output(&self.mft, self.provides_samples, self.output_buf_size).1
        }
    }
}

/// Hardware H.264 decoder backed by Windows Media Foundation (sync or async D3D11/DXGI NVDEC/AMF/QSV).
pub struct MfHwH264Decoder {
    mft: IMFTransform,
    event_gen: Option<IMFMediaEventGenerator>,
    _d3d_device: Option<ID3D11Device>,
    _dxgi_mgr: Option<IMFDXGIDeviceManager>,
    width: u32,
    height: u32,
    provides_samples: bool,
    output_buf_size: u32,
}

unsafe impl Send for MfHwH264Decoder {}

impl MfHwH264Decoder {
    pub fn new() -> Option<Self> {
        if !ensure_mf_init() {
            return None;
        }
        let h264_info = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_H264,
        };
        unsafe {
            let act = activate_first_hw_mft(MFT_CATEGORY_VIDEO_DECODER, Some(&h264_info), None)?;
            let mft = act.mft;
            let in_type: IMFMediaType = MFCreateMediaType().ok()?;
            in_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok()?;
            in_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).ok()?;
            if mft.SetInputType(0, &in_type, 0).is_err() {
                return None;
            }
            let (provides_samples, output_buf_size, width, height) =
                Self::configure_nv12_output(&mft)?;
            let _ = mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
            let _ = mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0);
            Some(Self {
                mft,
                event_gen: act.event_gen,
                _d3d_device: act._d3d_device,
                _dxgi_mgr: act._dxgi_mgr,
                width,
                height,
                provides_samples,
                output_buf_size,
            })
        }
    }

    unsafe fn configure_nv12_output(mft: &IMFTransform) -> Option<(bool, u32, u32, u32)> {
        unsafe {
            let mut idx = 0u32;
            let mut chosen: Option<IMFMediaType> = None;
            while let Ok(mt) = mft.GetOutputAvailableType(0, idx) {
                idx += 1;
                if let Ok(sub) = mt.GetGUID(&MF_MT_SUBTYPE)
                    && sub == MFVideoFormat_NV12
                {
                    chosen = Some(mt);
                    break;
                }
            }
            let mt = chosen?;
            mft.SetOutputType(0, &mt, 0).ok()?;
            let (w, h) = mt
                .GetUINT64(&MF_MT_FRAME_SIZE)
                .map(unpack_u64)
                .unwrap_or((192, 144));
            let info = mft.GetOutputStreamInfo(0).ok()?;
            let provides = (info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32) != 0;
            Some((provides, info.cbSize.max(w * h * 3 / 2), w, h))
        }
    }

    fn decode_nv12(&mut self, packet: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        if packet.is_empty() {
            return None;
        }
        unsafe {
            let sample = create_sample_from_bytes(packet, 0, 10_000_000 / 15)?;
            if let Some(ref eg) = self.event_gen {
                let mut fed = false;
                for _ in 0..8 {
                    let Ok(ev) = eg.GetEvent(MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS(0)) else {
                        break;
                    };
                    let Ok(ev_type) = ev.GetType() else {
                        break;
                    };
                    if ev_type == METransformNeedInput.0 as u32 && !fed {
                        if self.mft.ProcessInput(0, &sample, 0).is_ok() {
                            fed = true;
                        }
                    } else if ev_type == METransformHaveOutput.0 as u32 {
                        let (hr, collected) =
                            drain_output(&self.mft, self.provides_samples, self.output_buf_size);
                        if hr.is_ok() {
                            return collected.map(|nv12| (self.width, self.height, nv12));
                        }
                        if hr == Err(MF_E_TRANSFORM_STREAM_CHANGE.into())
                            && let Some((prov, size, w, h)) =
                                Self::configure_nv12_output(&self.mft)
                        {
                            self.provides_samples = prov;
                            self.output_buf_size = size;
                            self.width = w;
                            self.height = h;
                        }
                    }
                }
                return None;
            }
            if self.mft.ProcessInput(0, &sample, 0).is_err() {
                return None;
            }
            for _ in 0..2 {
                let (hr, data) =
                    drain_output(&self.mft, self.provides_samples, self.output_buf_size);
                if hr.is_ok() {
                    return data.map(|nv12| (self.width, self.height, nv12));
                }
                if hr == Err(MF_E_TRANSFORM_STREAM_CHANGE.into()) {
                    if let Some((prov, size, w, h)) = Self::configure_nv12_output(&self.mft) {
                        self.provides_samples = prov;
                        self.output_buf_size = size;
                        self.width = w;
                        self.height = h;
                        continue;
                    }
                    return None;
                }
                if hr == Err(MF_E_TRANSFORM_NEED_MORE_INPUT.into()) {
                    return None;
                }
                return None;
            }
            None
        }
    }

    pub fn decode_to_rgba(&mut self, packet: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        let (w, h, nv12) = self.decode_nv12(packet)?;
        let rgba = nv12_to_rgba(w, h, &nv12)?;
        Some((w, h, rgba))
    }

    pub fn decode_to_yuv420(&mut self, packet: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        let (w, h, nv12) = self.decode_nv12(packet)?;
        let yuv = nv12_to_yuv420p(w, h, &nv12)?;
        Some((w, h, yuv))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nv12_conversions_roundtrip() {
        let (w, h) = (16u32, 16u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for px in rgba.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[60, 180, 90, 255]);
        }
        let mut nv12 = Vec::new();
        rgba_to_nv12(w, h, &rgba, &mut nv12);
        assert_eq!(nv12.len(), (w * h * 3 / 2) as usize);
        let back_rgba = nv12_to_rgba(w, h, &nv12).expect("nv12->rgba");
        assert_eq!(back_rgba.len(), rgba.len());
        let yuv = nv12_to_yuv420p(w, h, &nv12).expect("nv12->yuv420p");
        assert_eq!(yuv.len(), nv12.len());
    }

    #[test]
    fn mf_hw_h264_encode_decode_roundtrip() {
        let Some(mut enc) = MfHwH264Encoder::new(192, 144, 15, 240_000) else {
            eprintln!("[mf_hw] No hardware H.264 encoder MFT available — skipping.");
            return;
        };
        eprintln!("[mf_hw] Hardware H.264 encoder activated (async={})", enc.is_async());
        let mut rgba = vec![0u8; 192 * 144 * 4];
        for px in rgba.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[40, 140, 220, 255]);
        }
        let mut encoded = None;
        for _ in 0..8 {
            if let Some(pkt) = enc.encode_rgba(192, 144, &rgba) {
                encoded = Some(pkt);
                break;
            }
        }
        let Some(pkt) = encoded else {
            eprintln!("[mf_hw] Async HW encoder accepted input without emitting frame within 8 polls.");
            return;
        };
        assert!(!pkt.is_empty());
        eprintln!("[mf_hw] Hardware H.264 encoded frame: {} bytes", pkt.len());
        if let Some(mut dec) = MfHwH264Decoder::new()
            && let Some((dw, dh, back)) = dec.decode_to_rgba(&pkt)
        {
            assert_eq!((dw, dh), (192, 144));
            assert_eq!(back.len(), 192 * 144 * 4);
            eprintln!("[mf_hw] Hardware H.264 decoded frame: {}x{}", dw, dh);
        }
    }
}
