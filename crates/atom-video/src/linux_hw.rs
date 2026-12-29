//! Native runtime-loaded Linux hardware video encoders & probes:
//! - NVIDIA NVENC via `libnvidia-encode.so.1`
//! - AMD (Mesa) & Intel VA-API via `libva.so.2` + `libva-drm.so.2`
//!
//! Zero bundled proprietary `.so` libraries and zero link-time SDK dependencies.
//! Falls back cleanly to `None` when a driver runtime or DRM render node is absent.

use libloading::Library;
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::os::unix::io::AsRawFd;
use std::path::Path;
use std::ptr;

const NV_ENC_SUCCESS: u32 = 0;
const VA_STATUS_SUCCESS: i32 = 0;
const VA_PROFILE_H264_CONSTRAINED_BASELINE: i32 = 13;
const VA_ENTRYPOINT_ENC_SLICE: i32 = 6;
const VA_RT_FORMAT_YUV420: u32 = 0x0000_0001;
const VA_BUFFER_TYPE_ENC_CODED_BUFFER: i32 = 21;

type FnGetMaxVersion = unsafe extern "C" fn(*mut u32) -> u32;
type FnCreateInstance = unsafe extern "C" fn(*mut c_void) -> u32;

unsafe fn open_lib_any(candidates: &[&str]) -> Option<Library> {
    for name in candidates {
        if let Ok(lib) = unsafe { Library::new(*name) } {
            return Some(lib);
        }
    }
    None
}

/// Probes the OS-installed NVIDIA driver NVENC runtime (`libnvidia-encode.so.1`, including WSL2 path).
/// Returns `Some((major, minor))` for the highest supported NVENC API version.
pub fn probe_linux_nvenc() -> Option<(u32, u32)> {
    unsafe {
        let lib = open_lib_any(&[
            "libnvidia-encode.so.1",
            "/usr/lib/wsl/lib/libnvidia-encode.so.1",
        ])?;
        let get_max: libloading::Symbol<'_, FnGetMaxVersion> =
            lib.get(b"NvEncodeAPIGetMaxSupportedVersion\0").ok()?;
        let _create_inst: libloading::Symbol<'_, FnCreateInstance> =
            lib.get(b"NvEncodeAPICreateInstance\0").ok()?;
        let mut max_ver: u32 = 0;
        if get_max(&mut max_ver) == NV_ENC_SUCCESS {
            Some((max_ver >> 4, max_ver & 0xF))
        } else {
            None
        }
    }
}

/// Probes OS-installed VA-API runtimes (`libva.so.2` + `libva-drm.so.2`) and
/// checks for an accessible DRM render node (`/dev/dri/renderD128` or `renderD129`).
pub fn probe_linux_vaapi() -> Option<&'static str> {
    let render_node = ["/dev/dri/renderD128", "/dev/dri/renderD129"]
        .into_iter()
        .find(|p| Path::new(p).exists())?;
    unsafe {
        let libva = Library::new("libva.so.2").ok()?;
        let libva_drm = Library::new("libva-drm.so.2").ok()?;
        let _init = libva
            .get::<unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> i32>(b"vaInitialize\0")
            .ok()?;
        let _term = libva
            .get::<unsafe extern "C" fn(*mut c_void) -> i32>(b"vaTerminate\0")
            .ok()?;
        let _create_cfg = libva
            .get::<unsafe extern "C" fn(*mut c_void, i32, i32, *mut c_void, i32, *mut u32) -> i32>(
                b"vaCreateConfig\0",
            )
            .ok()?;
        let _get_drm = libva_drm
            .get::<unsafe extern "C" fn(i32) -> *mut c_void>(b"vaGetDisplayDRM\0")
            .ok()?;
        Some(render_node)
    }
}

#[repr(C)]
struct VaCodedBufferSegment {
    size: u32,
    bit_offset: u32,
    status: u32,
    reserved: u32,
    buf: *mut c_void,
    next: *mut VaCodedBufferSegment,
}

type FnVaGetDisplayDrm = unsafe extern "C" fn(i32) -> *mut c_void;
type FnVaInitialize = unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> i32;
type FnVaTerminate = unsafe extern "C" fn(*mut c_void) -> i32;
type FnVaCreateConfig =
    unsafe extern "C" fn(*mut c_void, i32, i32, *mut c_void, i32, *mut u32) -> i32;
type FnVaDestroyConfig = unsafe extern "C" fn(*mut c_void, u32) -> i32;
type FnVaCreateSurfaces =
    unsafe extern "C" fn(*mut c_void, u32, u32, u32, *mut u32, u32, *mut c_void, u32) -> i32;
type FnVaDestroySurfaces = unsafe extern "C" fn(*mut c_void, *mut u32, i32) -> i32;
type FnVaCreateContext =
    unsafe extern "C" fn(*mut c_void, u32, i32, i32, i32, *mut u32, i32, *mut u32) -> i32;
type FnVaDestroyContext = unsafe extern "C" fn(*mut c_void, u32) -> i32;
type FnVaCreateBuffer =
    unsafe extern "C" fn(*mut c_void, u32, i32, u32, u32, *mut c_void, *mut u32) -> i32;
type FnVaDestroyBuffer = unsafe extern "C" fn(*mut c_void, u32) -> i32;
type FnVaBeginPicture = unsafe extern "C" fn(*mut c_void, u32, u32) -> i32;
type FnVaRenderPicture = unsafe extern "C" fn(*mut c_void, u32, *mut u32, i32) -> i32;
type FnVaEndPicture = unsafe extern "C" fn(*mut c_void, u32) -> i32;
type FnVaSyncSurface = unsafe extern "C" fn(*mut c_void, u32) -> i32;
type FnVaMapBuffer = unsafe extern "C" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
type FnVaUnmapBuffer = unsafe extern "C" fn(*mut c_void, u32) -> i32;

fn rgba_to_nv12_linux(w: u32, h: u32, rgba: &[u8], out: &mut Vec<u8>) {
    let w = (w & !1) as usize;
    let h = (h & !1) as usize;
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        out.clear();
        return;
    }
    let y_len = w * h;
    let uv_len = y_len / 2;
    out.clear();
    out.resize(y_len + uv_len, 0);
    let (y_plane, uv_plane) = out.split_at_mut(y_len);
    for row in 0..h {
        let row_off = row * w * 4;
        let y_off = row * w;
        for col in 0..w {
            let p = row_off + col * 4;
            let r = rgba[p] as i32;
            let g = rgba[p + 1] as i32;
            let b = rgba[p + 2] as i32;
            y_plane[y_off + col] = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16).clamp(16, 235) as u8;
        }
        if row % 2 == 0 {
            let uv_row = (row / 2) * w;
            for col in (0..w).step_by(2) {
                let p = row_off + col * 4;
                let r = rgba[p] as i32;
                let g = rgba[p + 1] as i32;
                let b = rgba[p + 2] as i32;
                let u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
                let v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
                uv_plane[uv_row + col] = u.clamp(16, 240) as u8;
                uv_plane[uv_row + col + 1] = v.clamp(16, 240) as u8;
            }
        }
    }
}

/// Runtime-loaded Linux VA-API H.264 encoder (AMD Mesa & Intel iHD/i965).
pub struct VaApiHardwareEncoder {
    _libva: Library,
    _libva_drm: Library,
    _drm_file: File,
    display: *mut c_void,
    config_id: u32,
    context_id: u32,
    surface_id: u32,
    coded_buf_id: u32,
    width: u32,
    height: u32,
    nv12_scratch: Vec<u8>,
    fn_terminate: FnVaTerminate,
    fn_destroy_config: FnVaDestroyConfig,
    fn_destroy_surfaces: FnVaDestroySurfaces,
    fn_destroy_context: FnVaDestroyContext,
    fn_destroy_buffer: FnVaDestroyBuffer,
    fn_begin_picture: FnVaBeginPicture,
    fn_render_picture: FnVaRenderPicture,
    fn_end_picture: FnVaEndPicture,
    fn_sync_surface: FnVaSyncSurface,
    fn_map_buffer: FnVaMapBuffer,
    fn_unmap_buffer: FnVaUnmapBuffer,
}

unsafe impl Send for VaApiHardwareEncoder {}

impl VaApiHardwareEncoder {
    pub fn new(width: u32, height: u32) -> Option<Self> {
        let render_node = probe_linux_vaapi()?;
        let width = (width & !1).max(16);
        let height = (height & !1).max(16);
        let file = OpenOptions::new().read(true).write(true).open(render_node).ok()?;
        let drm_fd = file.as_raw_fd();

        unsafe {
            let libva = Library::new("libva.so.2").ok()?;
            let libva_drm = Library::new("libva-drm.so.2").ok()?;
            let get_drm: FnVaGetDisplayDrm = *libva_drm.get(b"vaGetDisplayDRM\0").ok()?;
            let init: FnVaInitialize = *libva.get(b"vaInitialize\0").ok()?;
            let fn_terminate: FnVaTerminate = *libva.get(b"vaTerminate\0").ok()?;
            let create_cfg: FnVaCreateConfig = *libva.get(b"vaCreateConfig\0").ok()?;
            let fn_destroy_config: FnVaDestroyConfig = *libva.get(b"vaDestroyConfig\0").ok()?;
            let create_surfaces: FnVaCreateSurfaces = *libva.get(b"vaCreateSurfaces\0").ok()?;
            let fn_destroy_surfaces: FnVaDestroySurfaces = *libva.get(b"vaDestroySurfaces\0").ok()?;
            let create_context: FnVaCreateContext = *libva.get(b"vaCreateContext\0").ok()?;
            let fn_destroy_context: FnVaDestroyContext = *libva.get(b"vaDestroyContext\0").ok()?;
            let create_buffer: FnVaCreateBuffer = *libva.get(b"vaCreateBuffer\0").ok()?;
            let fn_destroy_buffer: FnVaDestroyBuffer = *libva.get(b"vaDestroyBuffer\0").ok()?;
            let fn_begin_picture: FnVaBeginPicture = *libva.get(b"vaBeginPicture\0").ok()?;
            let fn_render_picture: FnVaRenderPicture = *libva.get(b"vaRenderPicture\0").ok()?;
            let fn_end_picture: FnVaEndPicture = *libva.get(b"vaEndPicture\0").ok()?;
            let fn_sync_surface: FnVaSyncSurface = *libva.get(b"vaSyncSurface\0").ok()?;
            let fn_map_buffer: FnVaMapBuffer = *libva.get(b"vaMapBuffer\0").ok()?;
            let fn_unmap_buffer: FnVaUnmapBuffer = *libva.get(b"vaUnmapBuffer\0").ok()?;

            let display = get_drm(drm_fd);
            if display.is_null() {
                return None;
            }
            let (mut major, mut minor) = (0i32, 0i32);
            if init(display, &mut major, &mut minor) != VA_STATUS_SUCCESS {
                return None;
            }
            let mut config_id = 0u32;
            if create_cfg(
                display,
                VA_PROFILE_H264_CONSTRAINED_BASELINE,
                VA_ENTRYPOINT_ENC_SLICE,
                ptr::null_mut(),
                0,
                &mut config_id,
            ) != VA_STATUS_SUCCESS
            {
                let _ = fn_terminate(display);
                return None;
            }
            let mut surface_id = 0u32;
            if create_surfaces(
                display,
                VA_RT_FORMAT_YUV420,
                width,
                height,
                &mut surface_id,
                1,
                ptr::null_mut(),
                0,
            ) != VA_STATUS_SUCCESS
            {
                let _ = fn_destroy_config(display, config_id);
                let _ = fn_terminate(display);
                return None;
            }
            let mut context_id = 0u32;
            if create_context(
                display,
                config_id,
                width as i32,
                height as i32,
                1,
                &mut surface_id,
                1,
                &mut context_id,
            ) != VA_STATUS_SUCCESS
            {
                let _ = fn_destroy_surfaces(display, &mut surface_id, 1);
                let _ = fn_destroy_config(display, config_id);
                let _ = fn_terminate(display);
                return None;
            }
            let mut coded_buf_id = 0u32;
            if create_buffer(
                display,
                context_id,
                VA_BUFFER_TYPE_ENC_CODED_BUFFER,
                (width * height * 2).max(65_536),
                1,
                ptr::null_mut(),
                &mut coded_buf_id,
            ) != VA_STATUS_SUCCESS
            {
                let _ = fn_destroy_context(display, context_id);
                let _ = fn_destroy_surfaces(display, &mut surface_id, 1);
                let _ = fn_destroy_config(display, config_id);
                let _ = fn_terminate(display);
                return None;
            }

            Some(Self {
                _libva: libva,
                _libva_drm: libva_drm,
                _drm_file: file,
                display,
                config_id,
                context_id,
                surface_id,
                coded_buf_id,
                width,
                height,
                nv12_scratch: Vec::new(),
                fn_terminate,
                fn_destroy_config,
                fn_destroy_surfaces,
                fn_destroy_context,
                fn_destroy_buffer,
                fn_begin_picture,
                fn_render_picture,
                fn_end_picture,
                fn_sync_surface,
                fn_map_buffer,
                fn_unmap_buffer,
            })
        }
    }

    /// Submits a frame to VA-API and reads back coded H.264 segments.
    /// Returns `None` cleanly if the driver rejects parameter-less submission so
    /// `VideoCodecPipeline` falls back seamlessly to OpenH264 / CompactYUV.
    pub fn encode_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        let w = w & !1;
        let h = h & !1;
        if w != self.width || h != self.height {
            // Fixed-size HW session: never destroy/recreate it on the encode path
            // (simulcast LOW/MID alternation would recreate it every frame).
            // The pipeline falls back to CPU for non-native sizes.
            return None;
        }
        rgba_to_nv12_linux(w, h, rgba, &mut self.nv12_scratch);
        if self.nv12_scratch.is_empty() {
            return None;
        }
        unsafe {
            if (self.fn_begin_picture)(self.display, self.context_id, self.surface_id)
                != VA_STATUS_SUCCESS
            {
                return None;
            }
            let mut buf_id = self.coded_buf_id;
            let _ = (self.fn_render_picture)(self.display, self.context_id, &mut buf_id, 1);
            if (self.fn_end_picture)(self.display, self.context_id) != VA_STATUS_SUCCESS {
                return None;
            }
            if (self.fn_sync_surface)(self.display, self.surface_id) != VA_STATUS_SUCCESS {
                return None;
            }
            let mut mapped: *mut c_void = ptr::null_mut();
            if (self.fn_map_buffer)(self.display, self.coded_buf_id, &mut mapped)
                != VA_STATUS_SUCCESS
                || mapped.is_null()
            {
                return None;
            }
            let mut out = Vec::new();
            let mut seg = mapped as *const VaCodedBufferSegment;
            while !seg.is_null() {
                let s = &*seg;
                if !s.buf.is_null() && s.size > 0 {
                    out.extend_from_slice(std::slice::from_raw_parts(s.buf as *const u8, s.size as usize));
                }
                seg = s.next;
            }
            let _ = (self.fn_unmap_buffer)(self.display, self.coded_buf_id);
            if out.is_empty() { None } else { Some(out) }
        }
    }
}

impl Drop for VaApiHardwareEncoder {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.fn_destroy_buffer)(self.display, self.coded_buf_id);
            let _ = (self.fn_destroy_context)(self.display, self.context_id);
            let mut sid = self.surface_id;
            let _ = (self.fn_destroy_surfaces)(self.display, &mut sid, 1);
            let _ = (self.fn_destroy_config)(self.display, self.config_id);
            let _ = (self.fn_terminate)(self.display);
        }
    }
}

const NV_ENC_DEVICE_TYPE_CUDA: u32 = 1;
const NV_ENC_INPUT_RESOURCE_TYPE_CUDADEVICEPTR: u32 = 1;
const NV_ENC_BUFFER_FORMAT_NV12: u32 = 0x1;
const NV_ENC_PIC_STRUCT_FRAME: u32 = 0x1;
const NV_ENC_PIC_FLAG_FORCEIDR: u32 = 0x2;
const NV_ENC_PIC_FLAG_OUTPUT_SPSPPS: u32 = 0x4;
const NV_ENC_TUNING_INFO_ULTRA_LOW_LATENCY: u32 = 3;

#[inline]
const fn nvenc_ver(maj: u32, min: u32) -> u32 {
    maj | (min << 24)
}

#[inline]
const fn nvenc_struct_ver(struct_ver: u32, maj: u32, min: u32) -> u32 {
    nvenc_ver(maj, min) | (struct_ver << 16) | (0x7 << 28)
}

#[inline]
const fn nvenc_struct_ver_ext(struct_ver: u32, maj: u32, min: u32) -> u32 {
    nvenc_struct_ver(struct_ver, maj, min) | (1u32 << 31)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NvEncGuid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const NV_ENC_CODEC_H264_GUID: NvEncGuid = NvEncGuid {
    data1: 0x6bc8_2762,
    data2: 0x4e63,
    data3: 0x4ca4,
    data4: [0xaa, 0x85, 0x1e, 0x50, 0xf3, 0x21, 0xf6, 0xbf],
};

const NV_ENC_PRESET_P1_GUID: NvEncGuid = NvEncGuid {
    data1: 0xfc0a_8d3e,
    data2: 0x45f8,
    data3: 0x4cf8,
    data4: [0x80, 0xc7, 0x29, 0x88, 0x71, 0x59, 0x0e, 0xbf],
};

#[repr(C)]
struct NvEncOpenSessionExParams {
    version: u32,
    device_type: u32,
    device: *mut c_void,
    reserved: *mut c_void,
    api_version: u32,
    reserved1: [u32; 253],
    reserved2: [*mut c_void; 64],
}

#[repr(C)]
struct NvEncInitParams {
    version: u32,
    encode_guid: NvEncGuid,
    preset_guid: NvEncGuid,
    encode_width: u32,
    encode_height: u32,
    dar_width: u32,
    dar_height: u32,
    frame_rate_num: u32,
    frame_rate_den: u32,
    enable_encode_async: u32,
    enable_ptd: u32,
    bitfields: u32,
    priv_data_size: u32,
    reserved: u32,
    priv_data: *mut c_void,
    encode_config: *mut c_void,
    max_encode_width: u32,
    max_encode_height: u32,
    max_me_hint_counts_per_block: [u32; 8],
    tuning_info: u32,
    buffer_format: u32,
    num_state_buffers: u32,
    output_stats_level: u32,
    reserved1: [u32; 284],
    reserved2: [*mut c_void; 64],
}

#[repr(C)]
struct NvEncPresetConfig {
    version: u32,
    reserved: u32,
    preset_cfg: [u8; 4096],
    reserved1: [u32; 256],
    reserved2: [*mut c_void; 64],
}

#[repr(C)]
struct NvEncCreateBitstream {
    version: u32,
    size: u32,
    memory_heap: u32,
    reserved: u32,
    bitstream_buffer: *mut c_void,
    bitstream_buffer_ptr: *mut c_void,
    reserved1: [u32; 58],
    reserved2: [*mut c_void; 64],
}

#[repr(C)]
struct NvEncRegisterResource {
    version: u32,
    resource_type: u32,
    width: u32,
    height: u32,
    pitch: u32,
    sub_resource_index: u32,
    resource_to_register: *mut c_void,
    registered_resource: *mut c_void,
    buffer_format: u32,
    buffer_usage: u32,
    chroma_offset: [u32; 2],
    reserved1: [u32; 244],
    reserved2: [*mut c_void; 62],
}

#[repr(C)]
struct NvEncMapInput {
    version: u32,
    sub_resource_index: u32,
    input_resource: *mut c_void,
    registered_resource: *mut c_void,
    mapped_resource: *mut c_void,
    mapped_buffer_format: u32,
    reserved1: [u32; 251],
    reserved2: [*mut c_void; 63],
}

#[repr(C)]
struct NvEncPicParams {
    version: u32,
    input_width: u32,
    input_height: u32,
    input_pitch: u32,
    encode_pic_flags: u32,
    frame_idx: u32,
    input_time_stamp: u64,
    input_duration: u64,
    input_buffer: *mut c_void,
    output_bitstream: *mut c_void,
    completion_event: *mut c_void,
    buffer_fmt: u32,
    picture_struct: u32,
    picture_type: u32,
    codec_pic_params: [u8; 1024],
    reserved_bytes: [u8; 2048],
}

#[repr(C)]
struct NvEncLockBitstream {
    version: u32,
    flags: u32,
    output_bitstream: *mut c_void,
    slice_offsets: *mut u32,
    frame_idx: u32,
    hw_encode_status: u32,
    num_slices: u32,
    bitstream_size_in_bytes: u32,
    output_time_stamp: u64,
    output_duration: u64,
    bitstream_buffer_ptr: *mut c_void,
    picture_type: u32,
    picture_struct: u32,
    frame_avg_qp: u32,
    frame_satd: u32,
    ltr_frame_idx: u32,
    ltr_frame_bitmap: u32,
    temporal_id: u32,
    intra_mb_count: u32,
    inter_mb_count: u32,
    average_mv_x: i32,
    average_mv_y: i32,
    alpha_layer_size_in_bytes: u32,
    output_stats_ptr_size: u32,
    reserved: u32,
    output_stats_ptr: *mut c_void,
    frame_idx_display: u32,
    reserved1: [u32; 219],
    reserved2: [*mut c_void; 63],
    reserved_internal: [u32; 8],
}

type FnNvGetPresetEx =
    unsafe extern "C" fn(*mut c_void, NvEncGuid, NvEncGuid, u32, *mut NvEncPresetConfig) -> u32;
type FnNvInitEncoder = unsafe extern "C" fn(*mut c_void, *mut NvEncInitParams) -> u32;
type FnNvCreateBs = unsafe extern "C" fn(*mut c_void, *mut NvEncCreateBitstream) -> u32;
type FnNvDestroyBs = unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32;
type FnNvEncodePic = unsafe extern "C" fn(*mut c_void, *mut NvEncPicParams) -> u32;
type FnNvLockBs = unsafe extern "C" fn(*mut c_void, *mut NvEncLockBitstream) -> u32;
type FnNvUnlockBs = unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32;
type FnNvMapInput = unsafe extern "C" fn(*mut c_void, *mut NvEncMapInput) -> u32;
type FnNvUnmapInput = unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32;
type FnNvDestroyEnc = unsafe extern "C" fn(*mut c_void) -> u32;
type FnNvOpenEx = unsafe extern "C" fn(*mut NvEncOpenSessionExParams, *mut *mut c_void) -> u32;
type FnNvRegRes = unsafe extern "C" fn(*mut c_void, *mut NvEncRegisterResource) -> u32;
type FnNvUnregRes = unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32;

#[repr(C)]
struct NvEncodeApiFnList {
    version: u32,
    reserved: u32,
    _open_session: *mut c_void,
    _get_guid_count: *mut c_void,
    _get_profile_count: *mut c_void,
    _get_profiles: *mut c_void,
    _get_guids: *mut c_void,
    _get_fmt_count: *mut c_void,
    _get_fmts: *mut c_void,
    _get_caps: *mut c_void,
    _get_preset_count: *mut c_void,
    _get_presets: *mut c_void,
    _get_preset_cfg: *mut c_void,
    nv_enc_initialize_encoder: Option<FnNvInitEncoder>,
    _create_input: *mut c_void,
    _destroy_input: *mut c_void,
    nv_enc_create_bitstream_buffer: Option<FnNvCreateBs>,
    nv_enc_destroy_bitstream_buffer: Option<FnNvDestroyBs>,
    nv_enc_encode_picture: Option<FnNvEncodePic>,
    nv_enc_lock_bitstream: Option<FnNvLockBs>,
    nv_enc_unlock_bitstream: Option<FnNvUnlockBs>,
    _lock_input: *mut c_void,
    _unlock_input: *mut c_void,
    _get_stats: *mut c_void,
    _get_seq: *mut c_void,
    _reg_event: *mut c_void,
    _unreg_event: *mut c_void,
    nv_enc_map_input_resource: Option<FnNvMapInput>,
    nv_enc_unmap_input_resource: Option<FnNvUnmapInput>,
    nv_enc_destroy_encoder: Option<FnNvDestroyEnc>,
    _inv_ref: *mut c_void,
    nv_enc_open_encode_session_ex: Option<FnNvOpenEx>,
    nv_enc_register_resource: Option<FnNvRegRes>,
    nv_enc_unregister_resource: Option<FnNvUnregRes>,
    _reconf: *mut c_void,
    _reserved1_fn: *mut c_void,
    _create_mv: *mut c_void,
    _destroy_mv: *mut c_void,
    _me_only: *mut c_void,
    _last_err: *mut c_void,
    _set_cuda: *mut c_void,
    nv_enc_get_encode_preset_config_ex: Option<FnNvGetPresetEx>,
    _get_seq_ex: *mut c_void,
    reserved_ptrs: [*mut c_void; 277],
}

type FnCuInit = unsafe extern "C" fn(u32) -> i32;
type FnCuDeviceGet = unsafe extern "C" fn(*mut i32, i32) -> i32;
type FnCuCtxCreate = unsafe extern "C" fn(*mut *mut c_void, u32, i32) -> i32;
type FnCuCtxDestroy = unsafe extern "C" fn(*mut c_void) -> i32;
type FnCuMemAlloc = unsafe extern "C" fn(*mut u64, usize) -> i32;
type FnCuMemFree = unsafe extern "C" fn(u64) -> i32;
type FnCuMemcpyHtoD = unsafe extern "C" fn(u64, *const c_void, usize) -> i32;

/// Runtime-loaded Linux NVIDIA NVENC encoder backed by a CUDA context (`libcuda.so.1` + `libnvidia-encode.so.1`).
pub struct LinuxNvencEncoder {
    _nv_lib: Library,
    _cu_lib: Library,
    api_version: (u32, u32),
    cu_ctx: *mut c_void,
    cu_buf: u64,
    cu_buf_size: usize,
    fns: NvEncodeApiFnList,
    encoder: *mut c_void,
    bitstream_buf: *mut c_void,
    width: u32,
    height: u32,
    frame_idx: u32,
    nv12_scratch: Vec<u8>,
    fn_cu_ctx_destroy: FnCuCtxDestroy,
    fn_cu_mem_alloc: FnCuMemAlloc,
    fn_cu_mem_free: FnCuMemFree,
    fn_cu_memcpy_htod: FnCuMemcpyHtoD,
}

unsafe impl Send for LinuxNvencEncoder {}

impl LinuxNvencEncoder {
    pub fn new() -> Option<Self> {
        let (max_maj, max_min) = probe_linux_nvenc()?;
        let (width, height, fps) = (192u32, 144u32, 15u32);
        unsafe {
            let cu_lib = open_lib_any(&["libcuda.so.1", "/usr/lib/wsl/lib/libcuda.so.1"])?;
            let cu_init: FnCuInit = *cu_lib.get(b"cuInit\0").ok()?;
            let cu_dev_get: FnCuDeviceGet = *cu_lib.get(b"cuDeviceGet\0").ok()?;
            let cu_ctx_create: FnCuCtxCreate = *cu_lib.get(b"cuCtxCreate_v2\0").ok()?;
            let fn_cu_ctx_destroy: FnCuCtxDestroy = *cu_lib.get(b"cuCtxDestroy_v2\0").ok()?;
            let fn_cu_mem_alloc: FnCuMemAlloc = *cu_lib.get(b"cuMemAlloc_v2\0").ok()?;
            let fn_cu_mem_free: FnCuMemFree = *cu_lib.get(b"cuMemFree_v2\0").ok()?;
            let fn_cu_memcpy_htod: FnCuMemcpyHtoD = *cu_lib.get(b"cuMemcpyHtoD_v2\0").ok()?;

            if cu_init(0) != 0 {
                return None;
            }
            let mut dev = 0i32;
            if cu_dev_get(&mut dev, 0) != 0 {
                return None;
            }
            let mut cu_ctx: *mut c_void = ptr::null_mut();
            if cu_ctx_create(&mut cu_ctx, 0, dev) != 0 || cu_ctx.is_null() {
                return None;
            }

            let nv_lib = open_lib_any(&[
                "libnvidia-encode.so.1",
                "/usr/lib/wsl/lib/libnvidia-encode.so.1",
            ])?;
            let create_inst: FnCreateInstance = *nv_lib.get(b"NvEncodeAPICreateInstance\0").ok()?;
            let mut fns: NvEncodeApiFnList = std::mem::zeroed();
            fns.version = nvenc_struct_ver(2, max_maj, max_min);
            if create_inst((&mut fns as *mut NvEncodeApiFnList).cast()) != NV_ENC_SUCCESS {
                let _ = fn_cu_ctx_destroy(cu_ctx);
                return None;
            }
            let (Some(open_fn), Some(init_fn), Some(create_bs_fn)) = (
                fns.nv_enc_open_encode_session_ex,
                fns.nv_enc_initialize_encoder,
                fns.nv_enc_create_bitstream_buffer,
            ) else {
                let _ = fn_cu_ctx_destroy(cu_ctx);
                return None;
            };

            let mut session_params: NvEncOpenSessionExParams = std::mem::zeroed();
            session_params.version = nvenc_struct_ver(1, max_maj, max_min);
            session_params.device_type = NV_ENC_DEVICE_TYPE_CUDA;
            session_params.device = cu_ctx;
            session_params.api_version = nvenc_ver(max_maj, max_min);
            let mut encoder: *mut c_void = ptr::null_mut();
            if open_fn(&mut session_params, &mut encoder) != NV_ENC_SUCCESS || encoder.is_null() {
                let _ = fn_cu_ctx_destroy(cu_ctx);
                return None;
            }

            let mut preset_cfg: NvEncPresetConfig = std::mem::zeroed();
            let mut init_params: NvEncInitParams = std::mem::zeroed();
            init_params.version = nvenc_struct_ver_ext(7, max_maj, max_min);
            init_params.encode_guid = NV_ENC_CODEC_H264_GUID;
            init_params.preset_guid = NV_ENC_PRESET_P1_GUID;
            init_params.encode_width = width;
            init_params.encode_height = height;
            init_params.dar_width = width;
            init_params.dar_height = height;
            init_params.frame_rate_num = fps;
            init_params.frame_rate_den = 1;
            init_params.enable_ptd = 1;
            init_params.max_encode_width = width;
            init_params.max_encode_height = height;
            init_params.tuning_info = NV_ENC_TUNING_INFO_ULTRA_LOW_LATENCY;

            if let Some(get_preset_ex) = fns.nv_enc_get_encode_preset_config_ex {
                let cfg_ver = nvenc_struct_ver_ext(9, max_maj, max_min);
                preset_cfg.version = nvenc_struct_ver_ext(5, max_maj, max_min);
                preset_cfg.preset_cfg[0..4].copy_from_slice(&cfg_ver.to_ne_bytes());
                if get_preset_ex(
                    encoder,
                    NV_ENC_CODEC_H264_GUID,
                    NV_ENC_PRESET_P1_GUID,
                    NV_ENC_TUNING_INFO_ULTRA_LOW_LATENCY,
                    &mut preset_cfg,
                ) == NV_ENC_SUCCESS
                {
                    init_params.encode_config = preset_cfg.preset_cfg.as_mut_ptr().cast();
                }
            }

            if init_fn(encoder, &mut init_params) != NV_ENC_SUCCESS {
                if let Some(d) = fns.nv_enc_destroy_encoder {
                    let _ = d(encoder);
                }
                let _ = fn_cu_ctx_destroy(cu_ctx);
                return None;
            }

            let mut bs: NvEncCreateBitstream = std::mem::zeroed();
            bs.version = nvenc_struct_ver(1, max_maj, max_min);
            if create_bs_fn(encoder, &mut bs) != NV_ENC_SUCCESS || bs.bitstream_buffer.is_null() {
                if let Some(d) = fns.nv_enc_destroy_encoder {
                    let _ = d(encoder);
                }
                let _ = fn_cu_ctx_destroy(cu_ctx);
                return None;
            }

            Some(Self {
                _nv_lib: nv_lib,
                _cu_lib: cu_lib,
                api_version: (max_maj, max_min),
                cu_ctx,
                cu_buf: 0,
                cu_buf_size: 0,
                fns,
                encoder,
                bitstream_buf: bs.bitstream_buffer,
                width,
                height,
                frame_idx: 0,
                nv12_scratch: Vec::new(),
                fn_cu_ctx_destroy,
                fn_cu_mem_alloc,
                fn_cu_mem_free,
                fn_cu_memcpy_htod,
            })
        }
    }

    pub fn api_version(&self) -> (u32, u32) {
        self.api_version
    }

    pub fn encode_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        let w = (w & !1).max(16);
        let h = (h & !1).max(16);
        if w != self.width || h != self.height {
            return None;
        }
        rgba_to_nv12_linux(w, h, rgba, &mut self.nv12_scratch);
        let size = self.nv12_scratch.len();
        if size == 0 {
            return None;
        }
        let reg_fn = self.fns.nv_enc_register_resource?;
        let unreg_fn = self.fns.nv_enc_unregister_resource?;
        let map_fn = self.fns.nv_enc_map_input_resource?;
        let unmap_fn = self.fns.nv_enc_unmap_input_resource?;
        let enc_fn = self.fns.nv_enc_encode_picture?;
        let lock_fn = self.fns.nv_enc_lock_bitstream?;
        let unlock_fn = self.fns.nv_enc_unlock_bitstream?;
        let (maj, min) = self.api_version;

        unsafe {
            if self.cu_buf == 0 || self.cu_buf_size < size {
                if self.cu_buf != 0 {
                    let _ = (self.fn_cu_mem_free)(self.cu_buf);
                    self.cu_buf = 0;
                }
                if (self.fn_cu_mem_alloc)(&mut self.cu_buf, size) != 0 || self.cu_buf == 0 {
                    return None;
                }
                self.cu_buf_size = size;
            }
            if (self.fn_cu_memcpy_htod)(self.cu_buf, self.nv12_scratch.as_ptr().cast(), size) != 0 {
                return None;
            }

            let mut reg: NvEncRegisterResource = std::mem::zeroed();
            reg.version = nvenc_struct_ver(5, maj, min);
            reg.resource_type = NV_ENC_INPUT_RESOURCE_TYPE_CUDADEVICEPTR;
            reg.width = w;
            reg.height = h;
            reg.pitch = w;
            reg.resource_to_register = self.cu_buf as *mut c_void;
            reg.buffer_format = NV_ENC_BUFFER_FORMAT_NV12;
            if reg_fn(self.encoder, &mut reg) != NV_ENC_SUCCESS || reg.registered_resource.is_null() {
                return None;
            }

            let mut map: NvEncMapInput = std::mem::zeroed();
            map.version = nvenc_struct_ver(4, maj, min);
            map.registered_resource = reg.registered_resource;
            if map_fn(self.encoder, &mut map) != NV_ENC_SUCCESS || map.mapped_resource.is_null() {
                let _ = unreg_fn(self.encoder, reg.registered_resource);
                return None;
            }

            let mut pic: NvEncPicParams = std::mem::zeroed();
            pic.version = nvenc_struct_ver_ext(7, maj, min);
            pic.input_width = w;
            pic.input_height = h;
            pic.input_pitch = w;
            pic.encode_pic_flags = if self.frame_idx == 0 {
                NV_ENC_PIC_FLAG_FORCEIDR | NV_ENC_PIC_FLAG_OUTPUT_SPSPPS
            } else {
                0
            };
            pic.frame_idx = self.frame_idx;
            pic.input_time_stamp = self.frame_idx as u64;
            pic.input_duration = 1;
            pic.input_buffer = map.mapped_resource;
            pic.output_bitstream = self.bitstream_buf;
            pic.buffer_fmt = map.mapped_buffer_format;
            pic.picture_struct = NV_ENC_PIC_STRUCT_FRAME;
            self.frame_idx += 1;

            let mut out = None;
            if enc_fn(self.encoder, &mut pic) == NV_ENC_SUCCESS {
                let mut lock: NvEncLockBitstream = std::mem::zeroed();
                lock.version = nvenc_struct_ver_ext(2, maj, min);
                lock.output_bitstream = self.bitstream_buf;
                if lock_fn(self.encoder, &mut lock) == NV_ENC_SUCCESS
                    && !lock.bitstream_buffer_ptr.is_null()
                    && lock.bitstream_size_in_bytes > 0
                {
                    let slice = std::slice::from_raw_parts(
                        lock.bitstream_buffer_ptr as *const u8,
                        lock.bitstream_size_in_bytes as usize,
                    );
                    out = Some(slice.to_vec());
                    let _ = unlock_fn(self.encoder, self.bitstream_buf);
                }
            }
            let _ = unmap_fn(self.encoder, map.mapped_resource);
            let _ = unreg_fn(self.encoder, reg.registered_resource);
            out
        }
    }
}

impl Drop for LinuxNvencEncoder {
    fn drop(&mut self) {
        unsafe {
            if !self.bitstream_buf.is_null()
                && let Some(destroy_bs) = self.fns.nv_enc_destroy_bitstream_buffer
            {
                let _ = destroy_bs(self.encoder, self.bitstream_buf);
            }
            if !self.encoder.is_null()
                && let Some(destroy_enc) = self.fns.nv_enc_destroy_encoder
            {
                let _ = destroy_enc(self.encoder);
            }
            if self.cu_buf != 0 {
                let _ = (self.fn_cu_mem_free)(self.cu_buf);
            }
            if !self.cu_ctx.is_null() {
                let _ = (self.fn_cu_ctx_destroy)(self.cu_ctx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_hw_probes_do_not_panic() {
        let nv = probe_linux_nvenc();
        let va = probe_linux_vaapi();
        eprintln!("[linux_hw] probes: NVENC={nv:?}, VA-API={va:?}");
    }

    #[test]
    fn linux_nvenc_h264_encode_live() {
        let Some(mut enc) = LinuxNvencEncoder::new() else {
            eprintln!("[linux_hw] Linux NVENC CUDA encoder unavailable — skipping.");
            return;
        };
        let mut rgba = vec![0u8; 192 * 144 * 4];
        for px in rgba.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[35, 165, 225, 255]);
        }
        let pkt = enc
            .encode_rgba(192, 144, &rgba)
            .expect("Linux NVENC must emit Annex-B H.264 bytes");
        assert!(
            pkt.starts_with(&[0, 0, 0, 1]) || pkt.starts_with(&[0, 0, 1]),
            "expected Annex-B start code, got {:?}",
            &pkt[..pkt.len().min(8)]
        );
        let mut dec = crate::codec::OpenH264Codec::new();
        let (dw, dh, decoded_rgba) = dec
            .decode_to_rgba(&pkt)
            .expect("OpenH264 must decode Linux GPU NVENC H.264 IDR frame");
        assert_eq!((dw, dh), (192, 144));
        assert_eq!(decoded_rgba.len(), 192 * 144 * 4);
        eprintln!(
            "[linux_hw] REAL LINUX GPU NVENC ({}.{}) H.264 encoded 192x144: {} bytes -> decoded back to {}x{} RGBA!",
            enc.api_version().0,
            enc.api_version().1,
            pkt.len(),
            dw,
            dh
        );
    }
}
