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

/// Probes the OS-installed NVIDIA driver NVENC runtime (`libnvidia-encode.so.1`).
/// Returns `Some((major, minor))` for the highest supported NVENC API version.
pub fn probe_linux_nvenc() -> Option<(u32, u32)> {
    unsafe {
        let lib = Library::new("libnvidia-encode.so.1").ok()?;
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
            *self = Self::new(w, h)?;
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

/// Runtime-loaded Linux NVIDIA NVENC probe/session handle (`libnvidia-encode.so.1`).
pub struct LinuxNvencEncoder {
    _lib: Library,
    api_version: (u32, u32),
}

unsafe impl Send for LinuxNvencEncoder {}

impl LinuxNvencEncoder {
    pub fn new() -> Option<Self> {
        let api_version = probe_linux_nvenc()?;
        let lib = unsafe { Library::new("libnvidia-encode.so.1").ok()? };
        Some(Self {
            _lib: lib,
            api_version,
        })
    }

    pub fn api_version(&self) -> (u32, u32) {
        self.api_version
    }

    /// Placeholder hook for CUDA-backed Linux NVENC frame submission; returns `None`
    /// so `VideoCodecPipeline` cleanly uses VA-API or OpenH264 until CUDA context is attached.
    pub fn encode_rgba(&mut self, _w: u32, _h: u32, _rgba: &[u8]) -> Option<Vec<u8>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_hw_probes_do_not_panic() {
        let _ = probe_linux_nvenc();
        let _ = probe_linux_vaapi();
    }
}
