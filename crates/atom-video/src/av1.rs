//! Dynamic C-ABI `libdav1d` loader via `libloading`.
//! Resolves `dav1d_version`, `dav1d_default_settings`, `dav1d_open`, `dav1d_close`,
//! `dav1d_send_data`, `dav1d_get_picture`, and `dav1d_picture_unref` at runtime without
//! requiring `libdav1d` headers or `nasm` at compile time across the 8 CI targets.

use std::ffi::{CStr, c_char, c_int, c_void};

type PfnDav1dVersion = unsafe extern "C" fn() -> *const c_char;
type PfnDav1dDefaultSettings = unsafe extern "C" fn(*mut c_void);
type PfnDav1dOpen = unsafe extern "C" fn(*mut *mut c_void, *const c_void) -> c_int;
type PfnDav1dClose = unsafe extern "C" fn(*mut *mut c_void);
type PfnDav1dDataCreate = unsafe extern "C" fn(*mut Dav1dData, usize) -> *mut u8;
type PfnDav1dDataUnref = unsafe extern "C" fn(*mut Dav1dData);
type PfnDav1dSendData = unsafe extern "C" fn(*mut c_void, *mut Dav1dData) -> c_int;
type PfnDav1dGetPicture = unsafe extern "C" fn(*mut c_void, *mut Dav1dPicture) -> c_int;
type PfnDav1dPictureUnref = unsafe extern "C" fn(*mut Dav1dPicture);

#[repr(C)]
struct Dav1dData {
    data: *const u8,
    sz: usize,
    ref_ptr: *mut c_void,
    m: [u8; 64],
}

#[repr(C)]
struct Dav1dPictureParameters {
    w: c_int,
    h: c_int,
    layout: c_int,
    bpc: c_int,
}

#[repr(C)]
struct Dav1dPicture {
    seq_hdr: *mut c_void,
    frame_hdr: *mut c_void,
    data: [*mut c_void; 3],
    stride: [isize; 2],
    p: Dav1dPictureParameters,
    _tail: [u8; 256],
}

#[cfg(target_os = "windows")]
const DAV1D_CANDIDATES: &[&str] = &["dav1d.dll", "libdav1d.dll"];
#[cfg(target_os = "linux")]
const DAV1D_CANDIDATES: &[&str] = &[
    "libdav1d.so.7",
    "libdav1d.so",
    "/usr/lib/x86_64-linux-gnu/libdav1d.so.7",
    "/usr/lib/aarch64-linux-gnu/libdav1d.so.7",
    "/usr/lib64/libdav1d.so.7",
    "/usr/lib/libdav1d.so.7",
];
#[cfg(target_os = "macos")]
const DAV1D_CANDIDATES: &[&str] = &[
    "libdav1d.dylib",
    "/opt/homebrew/lib/libdav1d.dylib",
    "/usr/local/lib/libdav1d.dylib",
];
#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
const DAV1D_CANDIDATES: &[&str] = &[];

struct Dav1dApi {
    _lib: libloading::Library,
    version: String,
    default_settings: PfnDav1dDefaultSettings,
    open: PfnDav1dOpen,
    close: PfnDav1dClose,
    data_create: Option<PfnDav1dDataCreate>,
    data_unref: Option<PfnDav1dDataUnref>,
    send_data: PfnDav1dSendData,
    get_picture: PfnDav1dGetPicture,
    picture_unref: PfnDav1dPictureUnref,
}

// Function pointers loaded from a global process-lifetime shared library handle.
unsafe impl Send for Dav1dApi {}
unsafe impl Sync for Dav1dApi {}

impl Dav1dApi {
    fn try_load() -> Option<Self> {
        for name in DAV1D_CANDIDATES {
            let Ok(lib) = (unsafe { libloading::Library::new(name) }) else {
                continue;
            };
            unsafe {
                let Ok(version_fn) = lib.get::<PfnDav1dVersion>(b"dav1d_version\0") else {
                    continue;
                };
                let Ok(default_settings) =
                    lib.get::<PfnDav1dDefaultSettings>(b"dav1d_default_settings\0")
                else {
                    continue;
                };
                let Ok(open) = lib.get::<PfnDav1dOpen>(b"dav1d_open\0") else {
                    continue;
                };
                let Ok(close) = lib.get::<PfnDav1dClose>(b"dav1d_close\0") else {
                    continue;
                };
                let Ok(send_data) = lib.get::<PfnDav1dSendData>(b"dav1d_send_data\0") else {
                    continue;
                };
                let Ok(get_picture) = lib.get::<PfnDav1dGetPicture>(b"dav1d_get_picture\0") else {
                    continue;
                };
                let Ok(picture_unref) =
                    lib.get::<PfnDav1dPictureUnref>(b"dav1d_picture_unref\0")
                else {
                    continue;
                };

                let ptr = version_fn();
                let version = if ptr.is_null() {
                    "unknown".to_string()
                } else {
                    CStr::from_ptr(ptr).to_string_lossy().into_owned()
                };

                let ds = *default_settings;
                let op = *open;
                let cl = *close;
                let sd = *send_data;
                let gp = *get_picture;
                let pu = *picture_unref;
                let dc = lib
                    .get::<PfnDav1dDataCreate>(b"dav1d_data_create\0")
                    .ok()
                    .map(|s| *s);
                let du = lib
                    .get::<PfnDav1dDataUnref>(b"dav1d_data_unref\0")
                    .ok()
                    .map(|s| *s);

                return Some(Self {
                    _lib: lib,
                    version,
                    default_settings: ds,
                    open: op,
                    close: cl,
                    data_create: dc,
                    data_unref: du,
                    send_data: sd,
                    get_picture: gp,
                    picture_unref: pu,
                });
            }
        }
        None
    }
}

/// Probes whether a valid `libdav1d` shared library with all required C-ABI symbols is loadable.
pub fn is_dav1d_available() -> bool {
    Dav1dApi::try_load().is_some()
}

/// Optional AV1 decoder handle backed by dynamically loaded `libdav1d`.
pub struct Av1Decoder {
    api: Option<Dav1dApi>,
    ctx: *mut c_void,
}

unsafe impl Send for Av1Decoder {}

impl Default for Av1Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Av1Decoder {
    pub fn new() -> Self {
        let api = Dav1dApi::try_load();
        let mut ctx: *mut c_void = std::ptr::null_mut();
        if let Some(a) = api.as_ref() {
            unsafe {
                let mut settings = [0u8; 512];
                (a.default_settings)(settings.as_mut_ptr().cast());
                if (a.open)(&mut ctx, settings.as_ptr().cast()) != 0 {
                    ctx = std::ptr::null_mut();
                }
            }
        }
        Self { api, ctx }
    }

    pub fn is_available(&self) -> bool {
        self.api.is_some()
    }

    pub fn dav1d_version(&self) -> Option<&str> {
        self.api.as_ref().map(|a| a.version.as_str())
    }

    /// Attempts to decode an AV1 OBU frame to `(width, height, rgba)`.
    /// Safely returns `None` when `libdav1d` is not installed so `VideoCodecPipeline`
    /// falls back cleanly to `OpenH264Codec` / `CompactYuvCodec`.
    pub fn decode_to_rgba(&mut self, obu: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        let api = self.api.as_ref()?;
        if self.ctx.is_null() || obu.is_empty() {
            return None;
        }
        let create = api.data_create?;
        unsafe {
            let mut data: Dav1dData = std::mem::zeroed();
            let dst = create(&mut data, obu.len());
            if dst.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(obu.as_ptr(), dst, obu.len());
            let rc = (api.send_data)(self.ctx, &mut data);
            if rc != 0 {
                if let Some(du) = api.data_unref {
                    du(&mut data);
                }
                return None;
            }
            let mut pic: Dav1dPicture = std::mem::zeroed();
            if (api.get_picture)(self.ctx, &mut pic) != 0 {
                return None;
            }
            let w = pic.p.w.max(0) as usize;
            let h = pic.p.h.max(0) as usize;
            let result = if w > 0
                && h > 0
                && pic.p.bpc == 8
                && !pic.data[0].is_null()
                && !pic.data[1].is_null()
                && !pic.data[2].is_null()
            {
                let y_stride = pic.stride[0].max(0) as usize;
                let uv_stride = pic.stride[1].max(0) as usize;
                let y_ptr = pic.data[0] as *const u8;
                let u_ptr = pic.data[1] as *const u8;
                let v_ptr = pic.data[2] as *const u8;
                let mut rgba = vec![0u8; w * h * 4];
                for py in 0..h {
                    let y_row = std::slice::from_raw_parts(y_ptr.add(py * y_stride), w);
                    let cw = w.div_ceil(2);
                    let u_row = std::slice::from_raw_parts(u_ptr.add((py >> 1) * uv_stride), cw);
                    let v_row = std::slice::from_raw_parts(v_ptr.add((py >> 1) * uv_stride), cw);
                    for (px, (&yv, dst)) in y_row
                        .iter()
                        .zip(rgba[py * w * 4..(py + 1) * w * 4].as_chunks_mut::<4>().0.iter_mut())
                        .enumerate()
                    {
                        let y = (yv as i32 - 16).max(0) * 298 + 128;
                        let ci = px >> 1;
                        let u = u_row[ci] as i32 - 128;
                        let v = v_row[ci] as i32 - 128;
                        dst[0] = ((y + 409 * v) >> 8).clamp(0, 255) as u8;
                        dst[1] = ((y - 100 * u - 208 * v) >> 8).clamp(0, 255) as u8;
                        dst[2] = ((y + 516 * u) >> 8).clamp(0, 255) as u8;
                        dst[3] = 255;
                    }
                }
                Some((w as u32, h as u32, rgba))
            } else {
                None
            };
            (api.picture_unref)(&mut pic);
            result
        }
    }
}

impl Drop for Av1Decoder {
    fn drop(&mut self) {
        if let Some(api) = self.api.as_ref()
            && !self.ctx.is_null()
        {
            unsafe {
                (api.close)(&mut self.ctx);
            }
        }
    }
}

/// Pure-Rust software AV1 encoder backed by `rav1e` (`default-features = false`, zero C/nasm deps).
pub struct SoftwareAv1Encoder {
    ctx: rav1e::Context<u8>,
    width: usize,
    height: usize,
    yuv_scratch: Vec<u8>,
}

impl SoftwareAv1Encoder {
    pub fn new(width: u32, height: u32, fps: u32) -> Option<Self> {
        let w = (width & !1).max(16) as usize;
        let h = (height & !1).max(16) as usize;
        let mut enc_cfg = rav1e::EncoderConfig::with_speed_preset(10);
        enc_cfg.width = w;
        enc_cfg.height = h;
        enc_cfg.bit_depth = 8;
        enc_cfg.chroma_sampling = rav1e::prelude::ChromaSampling::Cs420;
        enc_cfg.low_latency = true;
        enc_cfg.time_base = rav1e::prelude::Rational {
            num: 1,
            den: fps.max(1) as u64,
        };
        enc_cfg.min_key_frame_interval = 1;
        enc_cfg.max_key_frame_interval = (fps.max(1) * 2) as u64;
        enc_cfg.quantizer = 100;
        let cfg = rav1e::Config::new().with_encoder_config(enc_cfg).with_threads(1);
        let ctx: rav1e::Context<u8> = cfg.new_context().ok()?;
        Some(Self {
            ctx,
            width: w,
            height: h,
            yuv_scratch: Vec::new(),
        })
    }

    pub fn encode_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        let w = (w & !1).max(16);
        let h = (h & !1).max(16);
        if w as usize != self.width || h as usize != self.height {
            *self = Self::new(w, h, 15)?;
        }
        crate::hw_codec::rgba_to_yuv420_fast(w, h, rgba, &mut self.yuv_scratch);
        let y_len = self.width * self.height;
        let cw = self.width / 2;
        let uv_len = cw * (self.height / 2);
        if self.yuv_scratch.len() < y_len + uv_len * 2 {
            return None;
        }
        let mut frame = self.ctx.new_frame();
        frame.planes[0].copy_from_raw_u8(&self.yuv_scratch[..y_len], self.width, 1);
        frame.planes[1].copy_from_raw_u8(&self.yuv_scratch[y_len..y_len + uv_len], cw, 1);
        frame.planes[2]
            .copy_from_raw_u8(&self.yuv_scratch[y_len + uv_len..y_len + uv_len * 2], cw, 1);

        if self.ctx.send_frame(frame).is_err() {
            return None;
        }
        self.ctx.flush();
        match self.ctx.receive_packet() {
            Ok(pkt) if !pkt.data.is_empty() => Some(pkt.data),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn av1_decoder_probe_safe_fallback() {
        let mut dec = Av1Decoder::new();
        assert_eq!(dec.is_available(), is_dav1d_available());
        if dec.is_available() {
            assert!(dec.dav1d_version().is_some());
        } else {
            assert!(dec.dav1d_version().is_none());
        }
        assert!(dec.decode_to_rgba(&[0x12, 0x00]).is_none());
    }

    #[test]
    fn software_av1_encoder_emits_obu_frame() {
        let mut enc = SoftwareAv1Encoder::new(192, 144, 15).expect("rav1e init");
        let mut rgba = vec![0u8; 192 * 144 * 4];
        for px in rgba.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[55, 180, 120, 255]);
        }
        let pkt = enc.encode_rgba(192, 144, &rgba).expect("rav1e packet");
        assert!(!pkt.is_empty());
        eprintln!("[av1] Software rav1e AV1 encoded 192x144 frame: {} bytes!", pkt.len());
    }
}
