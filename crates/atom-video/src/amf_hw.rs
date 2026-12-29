//! Native runtime-loaded AMD AMF hardware H.264 encoder (`amfrt64.dll`).
//!
//! Dynamically loads the OS-installed AMD Advanced Media Framework runtime via
//! `libloading` with zero bundled proprietary DLLs and zero SDK link-time dependencies.
//! Initializes `AMFFactory` -> `AMFContext` -> `InitDX11(NULL)` -> `AMFVideoEncoderVCE_AVC`,
//! uploads NV12 frames into `AMFSurface`, and extracts Annex-B H.264 bitstreams from `AMFBuffer`.

use crate::mf_hw::rgba_to_nv12;
use libloading::Library;
use std::ffi::c_void;
use std::ptr;
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
    D3D11_SDK_VERSION, ID3D11Device, ID3D11Multithread,
};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};

const PCI_VENDOR_AMD: u32 = 0x1002;

const AMF_OK: i32 = 0;
const AMF_REPEAT: i32 = 24;
const AMF_MEMORY_HOST: i32 = 1;
const AMF_MEMORY_DX11: i32 = 3;
const AMF_SURFACE_NV12: i32 = 1;
const AMF_DX11_0: i32 = 110;
const AMF_VARIANT_INT64: i32 = 2;
const AMF_VARIANT_RATE: i32 = 9;
const AMF_VIDEO_ENCODER_USAGE_ULTRA_LOW_LATENCY: i64 = 1;
const AMF_VIDEO_ENCODER_PROFILE_BASELINE: i64 = 66;
const AMF_VIDEO_ENCODER_RATE_CONTROL_METHOD_CBR: i64 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct AmfGuid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

/// `AMFBuffer` IID: `{b04b7248-b6f0-4321-b691-baa4740f9fcb}`
const IID_AMF_BUFFER: AmfGuid = AmfGuid {
    data1: 0xb04b_7248,
    data2: 0xb6f0,
    data3: 0x4321,
    data4: [0xb6, 0x91, 0xba, 0xa4, 0x74, 0x0f, 0x9f, 0xcb],
};

#[repr(C)]
#[derive(Clone, Copy)]
struct AmfVariantStruct {
    variant_type: i32,
    _pad: i32,
    data: [u8; 16],
}

impl AmfVariantStruct {
    fn from_int64(v: i64) -> Self {
        let mut data = [0u8; 16];
        data[0..8].copy_from_slice(&v.to_ne_bytes());
        Self {
            variant_type: AMF_VARIANT_INT64,
            _pad: 0,
            data,
        }
    }

    fn from_rate(num: u32, den: u32) -> Self {
        let mut data = [0u8; 16];
        data[0..4].copy_from_slice(&num.to_ne_bytes());
        data[4..8].copy_from_slice(&den.to_ne_bytes());
        Self {
            variant_type: AMF_VARIANT_RATE,
            _pad: 0,
            data,
        }
    }
}

#[repr(C)]
struct AmfFactoryVtbl {
    create_context: unsafe extern "system" fn(*mut AmfFactory, *mut *mut AmfContext) -> i32,
    create_component: unsafe extern "system" fn(
        *mut AmfFactory,
        *mut AmfContext,
        *const u16,
        *mut *mut AmfComponent,
    ) -> i32,
    _rest: [*const c_void; 5],
}

#[repr(C)]
struct AmfFactory {
    vtbl: *const AmfFactoryVtbl,
}

#[repr(C)]
struct AmfContextVtbl {
    acquire: unsafe extern "system" fn(*mut AmfContext) -> isize,
    release: unsafe extern "system" fn(*mut AmfContext) -> isize,
    query_interface: unsafe extern "system" fn(*mut AmfContext, *const AmfGuid, *mut *mut c_void) -> i32,
    _prop_storage: [*const c_void; 10],
    terminate: unsafe extern "system" fn(*mut AmfContext) -> i32,
    init_dx9: *const c_void,
    get_dx9_device: *const c_void,
    lock_dx9: *const c_void,
    unlock_dx9: *const c_void,
    init_dx11: unsafe extern "system" fn(*mut AmfContext, *mut c_void, i32) -> i32,
    _dx11_rest: [*const c_void; 3],
    _opencl: [*const c_void; 8],
    _opengl: [*const c_void; 5],
    _xv: [*const c_void; 4],
    _gralloc: [*const c_void; 4],
    alloc_buffer: *const c_void,
    alloc_surface: unsafe extern "system" fn(
        *mut AmfContext,
        i32,
        i32,
        i32,
        i32,
        *mut *mut AmfSurface,
    ) -> i32,
}

#[repr(C)]
struct AmfContext {
    vtbl: *const AmfContextVtbl,
}

#[repr(C)]
struct AmfComponentVtbl {
    acquire: unsafe extern "system" fn(*mut AmfComponent) -> isize,
    release: unsafe extern "system" fn(*mut AmfComponent) -> isize,
    query_interface:
        unsafe extern "system" fn(*mut AmfComponent, *const AmfGuid, *mut *mut c_void) -> i32,
    set_property: unsafe extern "system" fn(*mut AmfComponent, *const u16, AmfVariantStruct) -> i32,
    _prop_rest: [*const c_void; 9],
    _prop_ex: [*const c_void; 4],
    init: unsafe extern "system" fn(*mut AmfComponent, i32, i32, i32) -> i32,
    re_init: *const c_void,
    terminate: unsafe extern "system" fn(*mut AmfComponent) -> i32,
    drain: *const c_void,
    flush: *const c_void,
    submit_input: unsafe extern "system" fn(*mut AmfComponent, *mut AmfData) -> i32,
    query_output: unsafe extern "system" fn(*mut AmfComponent, *mut *mut AmfData) -> i32,
}

#[repr(C)]
struct AmfComponent {
    vtbl: *const AmfComponentVtbl,
}

#[repr(C)]
struct AmfDataVtbl {
    acquire: unsafe extern "system" fn(*mut AmfData) -> isize,
    release: unsafe extern "system" fn(*mut AmfData) -> isize,
    query_interface: unsafe extern "system" fn(*mut AmfData, *const AmfGuid, *mut *mut c_void) -> i32,
}

#[repr(C)]
struct AmfData {
    vtbl: *const AmfDataVtbl,
}

#[repr(C)]
struct AmfBufferVtbl {
    _iface: [*const c_void; 3],
    _prop: [*const c_void; 10],
    _data: [*const c_void; 10],
    _set_size: *const c_void,
    get_size: unsafe extern "system" fn(*mut AmfBuffer) -> usize,
    get_native: unsafe extern "system" fn(*mut AmfBuffer) -> *mut c_void,
}

#[repr(C)]
struct AmfBuffer {
    vtbl: *const AmfBufferVtbl,
}

#[repr(C)]
struct AmfSurfaceVtbl {
    acquire: unsafe extern "system" fn(*mut AmfSurface) -> isize,
    release: unsafe extern "system" fn(*mut AmfSurface) -> isize,
    _qi: *const c_void,
    _prop: [*const c_void; 10],
    _get_memory_type: *const c_void,
    _duplicate: *const c_void,
    convert: unsafe extern "system" fn(*mut AmfSurface, i32) -> i32,
    _data_rest: [*const c_void; 7],
    _get_format: *const c_void,
    get_planes_count: unsafe extern "system" fn(*mut AmfSurface) -> usize,
    get_plane_at: unsafe extern "system" fn(*mut AmfSurface, usize) -> *mut AmfPlane,
}

#[repr(C)]
struct AmfSurface {
    vtbl: *const AmfSurfaceVtbl,
}

#[repr(C)]
struct AmfPlaneVtbl {
    _iface: [*const c_void; 3],
    _get_type: *const c_void,
    get_native: unsafe extern "system" fn(*mut AmfPlane) -> *mut c_void,
    _pixel_size: *const c_void,
    _off_x: *const c_void,
    _off_y: *const c_void,
    get_width: unsafe extern "system" fn(*mut AmfPlane) -> i32,
    get_height: unsafe extern "system" fn(*mut AmfPlane) -> i32,
    get_hpitch: unsafe extern "system" fn(*mut AmfPlane) -> i32,
}

#[repr(C)]
struct AmfPlane {
    vtbl: *const AmfPlaneVtbl,
}

fn wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

type FnAmfQueryVersion = unsafe extern "C" fn(*mut u64) -> i32;
type FnAmfInit = unsafe extern "C" fn(u64, *mut *mut AmfFactory) -> i32;

fn create_amd_d3d11_device() -> Option<ID3D11Device> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut idx = 0u32;
        while let Ok(adapter) = factory.EnumAdapters1(idx) {
            idx += 1;
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if desc.VendorId != PCI_VENDOR_AMD {
                continue;
            }
            let levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
            let flags = D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT;
            let mut device: Option<ID3D11Device> = None;
            if D3D11CreateDevice(
                Some(&adapter.cast().ok()?),
                D3D_DRIVER_TYPE_UNKNOWN,
                windows::Win32::Foundation::HMODULE::default(),
                flags,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
            .is_ok()
                && let Some(device) = device
            {
                if let Ok(mt) = device.cast::<ID3D11Multithread>() {
                    let _ = mt.SetMultithreadProtected(true);
                }
                return Some(device);
            }
        }
        None
    }
}

/// Live hardware H.264 encoder powered directly by the OS AMD `amfrt64.dll` driver.
pub struct AmfHardwareEncoder {
    _lib: Library,
    _d3d11_device: ID3D11Device,
    context: *mut AmfContext,
    encoder: *mut AmfComponent,
    width: u32,
    height: u32,
    nv12_scratch: Vec<u8>,
}

unsafe impl Send for AmfHardwareEncoder {}

impl AmfHardwareEncoder {
    pub fn new(width: u32, height: u32, fps: u32, bitrate: u32) -> Option<Self> {
        let width = (width & !1).max(16);
        let height = (height & !1).max(16);
        let fps = fps.max(1);
        let bitrate = bitrate.max(64_000);

        unsafe {
            let d3d11_device = create_amd_d3d11_device()?;
            let lib = Library::new("amfrt64.dll").ok()?;
            let query: libloading::Symbol<'_, FnAmfQueryVersion> =
                lib.get(b"AMFQueryVersion\0").ok()?;
            let init: libloading::Symbol<'_, FnAmfInit> = lib.get(b"AMFInit\0").ok()?;

            let mut version: u64 = 0;
            if query(&mut version) != AMF_OK || version == 0 {
                return None;
            }
            let mut factory: *mut AmfFactory = ptr::null_mut();
            if init(version, &mut factory) != AMF_OK || factory.is_null() {
                return None;
            }

            let mut context: *mut AmfContext = ptr::null_mut();
            if ((*(*factory).vtbl).create_context)(factory, &mut context) != AMF_OK
                || context.is_null()
            {
                return None;
            }

            let rc = ((*(*context).vtbl).init_dx11)(context, d3d11_device.as_raw(), AMF_DX11_0);
            if rc != AMF_OK {
                ((*(*context).vtbl).terminate)(context);
                ((*(*context).vtbl).release)(context);
                return None;
            }

            let comp_id = wide_nul("AMFVideoEncoderVCE_AVC");
            let mut encoder: *mut AmfComponent = ptr::null_mut();
            let rc = ((*(*factory).vtbl).create_component)(
                factory,
                context,
                comp_id.as_ptr(),
                &mut encoder,
            );
            if rc != AMF_OK || encoder.is_null() {
                ((*(*context).vtbl).terminate)(context);
                ((*(*context).vtbl).release)(context);
                return None;
            }

            let set_prop = |name: &str, val: AmfVariantStruct| {
                let wname = wide_nul(name);
                let _ = ((*(*encoder).vtbl).set_property)(encoder, wname.as_ptr(), val);
            };
            set_prop(
                "Usage",
                AmfVariantStruct::from_int64(AMF_VIDEO_ENCODER_USAGE_ULTRA_LOW_LATENCY),
            );
            set_prop(
                "Profile",
                AmfVariantStruct::from_int64(AMF_VIDEO_ENCODER_PROFILE_BASELINE),
            );
            set_prop(
                "RateControlMethod",
                AmfVariantStruct::from_int64(AMF_VIDEO_ENCODER_RATE_CONTROL_METHOD_CBR),
            );
            set_prop("TargetBitrate", AmfVariantStruct::from_int64(bitrate as i64));
            set_prop("FrameRate", AmfVariantStruct::from_rate(fps, 1));
            set_prop("IDRPeriod", AmfVariantStruct::from_int64((fps * 2) as i64));

            let rc = ((*(*encoder).vtbl).init)(
                encoder,
                AMF_SURFACE_NV12,
                width as i32,
                height as i32,
            );
            if rc != AMF_OK {
                ((*(*encoder).vtbl).terminate)(encoder);
                ((*(*encoder).vtbl).release)(encoder);
                ((*(*context).vtbl).terminate)(context);
                ((*(*context).vtbl).release)(context);
                return None;
            }

            Some(Self {
                _lib: lib,
                _d3d11_device: d3d11_device,
                context,
                encoder,
                width,
                height,
                nv12_scratch: Vec::new(),
            })
        }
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

        unsafe {
            let mut surface: *mut AmfSurface = ptr::null_mut();
            let rc = ((*(*self.context).vtbl).alloc_surface)(
                self.context,
                AMF_MEMORY_HOST,
                AMF_SURFACE_NV12,
                w as i32,
                h as i32,
                &mut surface,
            );
            if rc != AMF_OK || surface.is_null() {
                return None;
            }

            let y_len = (w * h) as usize;
            let (src_y, src_uv) = self.nv12_scratch.split_at(y_len);
            if ((*(*surface).vtbl).get_planes_count)(surface) >= 2 {
                let y_plane = ((*(*surface).vtbl).get_plane_at)(surface, 0);
                let uv_plane = ((*(*surface).vtbl).get_plane_at)(surface, 1);
                if !y_plane.is_null() && !uv_plane.is_null() {
                    let y_dst = ((*(*y_plane).vtbl).get_native)(y_plane) as *mut u8;
                    let y_pitch = ((*(*y_plane).vtbl).get_hpitch)(y_plane).max(0) as usize;
                    let y_h = ((*(*y_plane).vtbl).get_height)(y_plane).max(0) as usize;
                    for row in 0..y_h.min(h as usize) {
                        let s = row * w as usize;
                        let d = row * y_pitch;
                        ptr::copy_nonoverlapping(src_y.as_ptr().add(s), y_dst.add(d), w as usize);
                    }
                    let uv_dst = ((*(*uv_plane).vtbl).get_native)(uv_plane) as *mut u8;
                    let uv_pitch = ((*(*uv_plane).vtbl).get_hpitch)(uv_plane).max(0) as usize;
                    let uv_h = ((*(*uv_plane).vtbl).get_height)(uv_plane).max(0) as usize;
                    for row in 0..uv_h.min((h / 2) as usize) {
                        let s = row * w as usize;
                        let d = row * uv_pitch;
                        ptr::copy_nonoverlapping(src_uv.as_ptr().add(s), uv_dst.add(d), w as usize);
                    }
                }
            }

            let _ = ((*(*surface).vtbl).convert)(surface, AMF_MEMORY_DX11);
            let submit_rc = ((*(*self.encoder).vtbl).submit_input)(self.encoder, surface as *mut AmfData);
            ((*(*surface).vtbl).release)(surface);
            if submit_rc != AMF_OK {
                #[cfg(test)]
                eprintln!("[amf_hw] submit_input rc={submit_rc}");
                return None;
            }

            // Bounded wait (was 30ms): encoding runs on the game tick thread.
            for _ in 0..5 {
                let mut data: *mut AmfData = ptr::null_mut();
                let qrc = ((*(*self.encoder).vtbl).query_output)(self.encoder, &mut data);
                if qrc == AMF_OK && !data.is_null() {
                    let mut buf: *mut c_void = ptr::null_mut();
                    let qi_rc = ((*(*data).vtbl).query_interface)(data, &IID_AMF_BUFFER, &mut buf);
                    let mut out = None;
                    if qi_rc == AMF_OK && !buf.is_null() {
                        let b = buf as *mut AmfBuffer;
                        let size = ((*(*b).vtbl).get_size)(b);
                        let ptr = ((*(*b).vtbl).get_native)(b) as *const u8;
                        if !ptr.is_null() && size > 0 {
                            out = Some(std::slice::from_raw_parts(ptr, size).to_vec());
                        }
                        let b_data = buf as *mut AmfData;
                        ((*(*b_data).vtbl).release)(b_data);
                    }
                    ((*(*data).vtbl).release)(data);
                    return out;
                }
                if qrc != AMF_REPEAT {
                    #[cfg(test)]
                    eprintln!("[amf_hw] query_output rc={qrc}");
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            None
        }
    }
}

impl Drop for AmfHardwareEncoder {
    fn drop(&mut self) {
        unsafe {
            if !self.encoder.is_null() {
                ((*(*self.encoder).vtbl).terminate)(self.encoder);
                ((*(*self.encoder).vtbl).release)(self.encoder);
            }
            if !self.context.is_null() {
                ((*(*self.context).vtbl).terminate)(self.context);
                ((*(*self.context).vtbl).release)(self.context);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amf_hw_probe_and_init() {
        let Some(mut enc) = AmfHardwareEncoder::new(192, 144, 15, 240_000) else {
            eprintln!("[amf_hw] AMD AMF hardware encoder unavailable on this GPU — skipping.");
            return;
        };
        let mut rgba = vec![0u8; 192 * 144 * 4];
        for px in rgba.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[200, 90, 40, 255]);
        }
        let Some(pkt) = enc.encode_rgba(192, 144, &rgba) else {
            panic!("AMD AMF encode_rgba returned None on initialized GPU encoder");
        };
        assert!(
            pkt.starts_with(&[0, 0, 0, 1]) || pkt.starts_with(&[0, 0, 1]),
            "expected Annex-B start code, got {:?}",
            &pkt[..pkt.len().min(8)]
        );
        let mut dec = crate::codec::OpenH264Codec::new();
        let (dw, dh, decoded_rgba) = dec
            .decode_to_rgba(&pkt)
            .expect("OpenH264 must decode GPU AMD AMF H.264 Annex-B IDR frame");
        assert_eq!((dw, dh), (192, 144));
        assert_eq!(decoded_rgba.len(), 192 * 144 * 4);
        eprintln!(
            "[amf_hw] REAL GPU AMD AMF H.264 encoded 192x144 frame: {} bytes -> decoded back to {}x{} RGBA!",
            pkt.len(),
            dw,
            dh
        );
    }
}
