use crate::av1::Av1Decoder;
use crate::codec::{CompactYuvCodec, OpenH264Codec, detect_platform_codec_caps};
use atom_protocol::CodecCaps;
use std::sync::atomic::{AtomicBool, Ordering};

static HW_ENCODE_ENABLED: AtomicBool = AtomicBool::new(true);
static HW_DECODE_ENABLED: AtomicBool = AtomicBool::new(true);
static PREFER_AV1: AtomicBool = AtomicBool::new(false);
static PREFER_AV1_DECODE: AtomicBool = AtomicBool::new(true);

/// Enables or disables GPU hardware video encoding globally (falls back to CPU OpenH264 / CompactYUV when false).
pub fn set_hw_encode_enabled(enabled: bool) {
    HW_ENCODE_ENABLED.store(enabled, Ordering::Relaxed);
}

/// Returns whether GPU hardware video encoding is currently enabled.
pub fn is_hw_encode_enabled() -> bool {
    HW_ENCODE_ENABLED.load(Ordering::Relaxed)
}

/// Enables or disables GPU hardware video decoding globally (falls back to CPU `libdav1d` / `OpenH264`).
pub fn set_hw_decode_enabled(enabled: bool) {
    HW_DECODE_ENABLED.store(enabled, Ordering::Relaxed);
}

/// Returns whether GPU hardware video decoding is currently enabled.
pub fn is_hw_decode_enabled() -> bool {
    HW_DECODE_ENABLED.load(Ordering::Relaxed)
}

/// Sets whether `VideoCodecPipeline` prefers AV1 (NVENC AV1 GPU -> rav1e CPU) over H.264.
pub fn set_prefer_av1(enabled: bool) {
    PREFER_AV1.store(enabled, Ordering::Relaxed);
}

/// Returns whether AV1 is currently preferred for encoding.
pub fn is_prefer_av1() -> bool {
    PREFER_AV1.load(Ordering::Relaxed)
}

/// Sets whether decoding prefers AV1 (`libdav1d`, default `true`) before H.264 fallback.
/// H.264 streams from other clients always decode seamlessly regardless of this setting.
pub fn set_prefer_av1_decode(enabled: bool) {
    PREFER_AV1_DECODE.store(enabled, Ordering::Relaxed);
}

/// Returns whether AV1 is currently preferred for decoding.
pub fn is_prefer_av1_decode() -> bool {
    PREFER_AV1_DECODE.load(Ordering::Relaxed)
}

/// Active video encoding/decoding backend selected for the current platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum HwVideoBackend {
    CompactYuv = 0,
    OpenH264Cpu = 1,
    VulkanVideo = 2,
    VideoToolbox = 3,
    Av1Software = 4,
    MediaFoundation = 5,
    NvencNative = 6,
    AmdAmf = 7,
    IntelQsv = 8,
    VaApi = 9,
}

/// Detects the best available video backend from platform codec capabilities.
/// Windows priority: NVIDIA NVENC -> AMD AMF -> Intel QSV/oneVPL -> Vulkan Video -> OpenH264 CPU -> CompactYUV.
/// Linux priority: NVIDIA NVENC -> VA-API (AMD/Intel) -> Vulkan Video -> AV1 -> OpenH264 CPU -> CompactYUV.
pub fn detect_hw_backend() -> HwVideoBackend {
    #[cfg(target_os = "windows")]
    {
        if crate::nvenc_native::probe_nvenc_driver().is_some() {
            return HwVideoBackend::NvencNative;
        }
        if crate::hw_vendors::probe_amd_amf().is_some() {
            return HwVideoBackend::AmdAmf;
        }
    }
    #[cfg(target_os = "linux")]
    {
        if crate::linux_hw::probe_linux_nvenc().is_some() {
            return HwVideoBackend::NvencNative;
        }
        if crate::linux_hw::probe_linux_vaapi().is_some() {
            return HwVideoBackend::VaApi;
        }
    }
    #[cfg(target_os = "macos")]
    if crate::macos_hw::probe_videotoolbox().is_some() {
        return HwVideoBackend::VideoToolbox;
    }
    let caps = detect_platform_codec_caps();
    #[cfg(target_os = "macos")]
    if (caps.0 & (CodecCaps::AV1_HW_ENC | CodecCaps::H264_HW_ENC)) != 0 {
        return HwVideoBackend::VideoToolbox;
    }
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    if (caps.0 & (CodecCaps::AV1_HW_ENC | CodecCaps::H264_HW_ENC)) != 0 {
        return HwVideoBackend::VulkanVideo;
    }
    if (caps.0 & CodecCaps::AV1_DAV1D_DEC) != 0 {
        return HwVideoBackend::Av1Software;
    }
    let h264 = OpenH264Codec::new();
    if h264.is_encoder_available() {
        HwVideoBackend::OpenH264Cpu
    } else {
        HwVideoBackend::CompactYuv
    }
}

/// Probes once (and caches) whether this GPU actually supports hardware AV1 encoding
/// (e.g. RTX 40/50 return `true`, RTX 20/30 return `false` and fall back to HW H.264).
pub fn has_hw_av1_encode() -> bool {
    static CACHED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CACHED.get_or_init(|| {
        #[cfg(target_os = "windows")]
        {
            crate::nvenc_native::NvencHardwareEncoder::new_av1(192, 144, 15).is_some()
        }
        #[cfg(not(target_os = "windows"))]
        {
            false
        }
    })
}

/// Converts RGBA8888 bytes to packed little-endian ABGR (`0xAABBGGRR`, native `NativeImage` order) in-place.
/// Actually on little-endian hosts `R, G, B, A` bytes ALREADY represent `0xAABBGGRR` as a `u32`,
/// so this helper normalizes alpha to opaque when needed and ensures 4-byte aligned copy semantics.
pub fn rgba_to_abgr_in_place(buf: &mut [u8]) {
    for px in buf.as_chunks_mut::<4>().0 {
        if px[3] == 0 {
            px[3] = 0xFF;
        }
    }
}

/// Fast fixed-point BT.601 planar YUV420p (I420) -> packed little-endian ABGR (`0xAABBGGRR` = `[R, G, B, 255]`).
/// Returns total bytes written (`w * h * 4`), or `0` if buffers are too small.
pub fn yuv420_to_abgr_fast(w: u32, h: u32, yuv: &[u8], out_abgr: &mut [u8]) -> usize {
    let w = w as usize;
    let h = h as usize;
    let cw = w.div_ceil(2);
    let ch = h.div_ceil(2);
    let y_len = w * h;
    let uv_len = cw * ch;
    let out_len = y_len * 4;
    if w == 0 || h == 0 || yuv.len() < y_len + uv_len * 2 || out_abgr.len() < out_len {
        return 0;
    }
    let y_plane = &yuv[..y_len];
    let u_plane = &yuv[y_len..y_len + uv_len];
    let v_plane = &yuv[y_len + uv_len..y_len + uv_len * 2];

    for (py, (y_row, out_row)) in y_plane
        .chunks_exact(w)
        .zip(out_abgr[..out_len].chunks_exact_mut(w * 4))
        .enumerate()
    {
        let c_row = (py >> 1) * cw;
        let u_row = &u_plane[c_row..c_row + cw];
        let v_row = &v_plane[c_row..c_row + cw];
        for (px, (&yv, dst)) in y_row.iter().zip(out_row.as_chunks_mut::<4>().0.iter_mut()).enumerate() {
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
    out_len
}

/// Fast fixed-point BT.601 RGBA -> planar YUV420p converter (zero allocation when `out_yuv` is reused).
pub fn rgba_to_yuv420_fast(w: u32, h: u32, rgba: &[u8], out_yuv: &mut Vec<u8>) {
    let w = (w & !1) as usize;
    let h = (h & !1) as usize;
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        out_yuv.clear();
        return;
    }
    let y_len = w * h;
    let cw = w / 2;
    let uv_len = cw * (h / 2);
    out_yuv.clear();
    out_yuv.resize(y_len + uv_len * 2, 0);
    let (y_plane, uv_planes) = out_yuv.split_at_mut(y_len);
    let (u_plane, v_plane) = uv_planes.split_at_mut(uv_len);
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
            let uv_off = (row / 2) * cw;
            let u_dst = &mut u_plane[uv_off..uv_off + cw];
            let v_dst = &mut v_plane[uv_off..uv_off + cw];
            for (px_pair, (u_out, v_out)) in px_row
                .as_chunks::<2>()
                .0
                .iter()
                .zip(u_dst.iter_mut().zip(v_dst.iter_mut()))
            {
                let p = &px_pair[0];
                let r = p[0] as i32;
                let g = p[1] as i32;
                let b = p[2] as i32;
                *u_out = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128).clamp(16, 240) as u8;
                *v_out = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128).clamp(16, 240) as u8;
            }
        }
    }
}

/// Unified video codec pipeline with automatic fallback:
/// Hardware (`NvencNative` -> `MediaFoundation` on Windows) -> AV1 (`Av1Decoder`) -> H.264 (`OpenH264Codec`) -> pure-Rust `CompactYuvCodec`.
pub struct VideoCodecPipeline {
    backend: HwVideoBackend,
    detected_hw: HwVideoBackend,
    #[cfg(target_os = "windows")]
    nvenc: Option<crate::nvenc_native::NvencHardwareEncoder>,
    #[cfg(target_os = "windows")]
    nvenc_av1: Option<crate::nvenc_native::NvencHardwareEncoder>,
    sw_av1: Option<crate::av1::SoftwareAv1Encoder>,
    #[cfg(target_os = "windows")]
    amf_enc: Option<crate::amf_hw::AmfHardwareEncoder>,
    #[cfg(target_os = "windows")]
    qsv_enc: Option<crate::qsv_hw::QsvHardwareEncoder>,
    #[cfg(target_os = "windows")]
    mf_enc: Option<crate::mf_hw::MfHwH264Encoder>,
    #[cfg(target_os = "windows")]
    mf_dec: Option<crate::mf_hw::MfHwH264Decoder>,
    #[cfg(target_os = "linux")]
    linux_nvenc: Option<crate::linux_hw::LinuxNvencEncoder>,
    #[cfg(target_os = "linux")]
    vaapi_enc: Option<crate::linux_hw::VaApiHardwareEncoder>,
    #[cfg(target_os = "macos")]
    vt_enc: Option<crate::macos_hw::VideoToolboxEncoder>,
    #[cfg(target_os = "macos")]
    vt_dec: Option<crate::macos_hw::VideoToolboxDecoder>,
    av1: Av1Decoder,
    h264: OpenH264Codec,
    compact: CompactYuvCodec,
    yuv_scratch: Vec<u8>,
    /// True when a hardware encoder session exists (created once in new(), fixed 192x144).
    hw_present: bool,
    /// Consecutive native-size frames where HW encode produced no packet.
    hw_misses: u32,
    /// Set after sustained HW misses; encoding then falls back to CPU permanently.
    hw_disabled: bool,
}

impl Default for VideoCodecPipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoCodecPipeline {
    pub fn new() -> Self {
        let detected_hw = detect_hw_backend();
        let av1 = Av1Decoder::new();
        let h264 = OpenH264Codec::new();
        #[cfg(target_os = "windows")]
        let nvenc = crate::nvenc_native::NvencHardwareEncoder::new(192, 144, 15);
        // Probe/create AV1 NVENC once here. Retrying this per frame (old behavior) ran a
        // full driver session open+init on the game thread on every frame whenever AV1
        // encode was unavailable (e.g. RTX 20/30 series), tanking FPS.
        #[cfg(target_os = "windows")]
        let nvenc_av1 = crate::nvenc_native::NvencHardwareEncoder::new_av1(192, 144, 15);
        #[cfg(target_os = "windows")]
        let amf_enc = if nvenc.is_none() {
            crate::amf_hw::AmfHardwareEncoder::new(192, 144, 15, 240_000)
        } else {
            None
        };
        #[cfg(target_os = "windows")]
        let qsv_enc: Option<crate::qsv_hw::QsvHardwareEncoder> = None;
        #[cfg(target_os = "windows")]
        let (mf_enc, mf_dec): (
            Option<crate::mf_hw::MfHwH264Encoder>,
            Option<crate::mf_hw::MfHwH264Decoder>,
        ) = (None, None);
        #[cfg(target_os = "linux")]
        let linux_nvenc = crate::linux_hw::LinuxNvencEncoder::new();
        #[cfg(target_os = "linux")]
        let vaapi_enc = crate::linux_hw::VaApiHardwareEncoder::new(192, 144);
        #[cfg(target_os = "macos")]
        let (vt_enc, vt_dec) = (
            crate::macos_hw::VideoToolboxEncoder::new(192, 144),
            crate::macos_hw::VideoToolboxDecoder::new(),
        );
        #[cfg(target_os = "windows")]
        let (has_nvenc, has_amf, has_qsv, has_mf, has_vaapi, has_vt) = (
            nvenc.is_some(),
            amf_enc.is_some(),
            qsv_enc.is_some(),
            mf_enc.is_some(),
            false,
            false,
        );
        #[cfg(target_os = "linux")]
        let (has_nvenc, has_amf, has_qsv, has_mf, has_vaapi, has_vt) = (
            linux_nvenc.is_some(),
            false,
            false,
            false,
            vaapi_enc.is_some(),
            false,
        );
        #[cfg(target_os = "macos")]
        let (has_nvenc, has_amf, has_qsv, has_mf, has_vaapi, has_vt) = (
            false,
            false,
            false,
            false,
            false,
            vt_enc.is_some(),
        );
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
        let (has_nvenc, has_amf, has_qsv, has_mf, has_vaapi, has_vt) =
            (false, false, false, false, false, false);
        let backend = if has_nvenc {
            HwVideoBackend::NvencNative
        } else if has_amf {
            HwVideoBackend::AmdAmf
        } else if has_qsv {
            HwVideoBackend::IntelQsv
        } else if has_vaapi {
            HwVideoBackend::VaApi
        } else if has_vt {
            HwVideoBackend::VideoToolbox
        } else if has_mf {
            HwVideoBackend::MediaFoundation
        } else if h264.is_encoder_available() {
            HwVideoBackend::OpenH264Cpu
        } else {
            HwVideoBackend::CompactYuv
        };
        #[cfg(target_os = "windows")]
        let has_av1 = nvenc_av1.is_some();
        #[cfg(not(target_os = "windows"))]
        let has_av1 = false;
        let hw_present =
            has_nvenc || has_amf || has_qsv || has_mf || has_vaapi || has_vt || has_av1;
        Self {
            backend,
            detected_hw,
            #[cfg(target_os = "windows")]
            nvenc,
            #[cfg(target_os = "windows")]
            nvenc_av1,
            sw_av1: None,
            #[cfg(target_os = "windows")]
            amf_enc,
            #[cfg(target_os = "windows")]
            qsv_enc,
            #[cfg(target_os = "windows")]
            mf_enc,
            #[cfg(target_os = "windows")]
            mf_dec,
            #[cfg(target_os = "linux")]
            linux_nvenc,
            #[cfg(target_os = "linux")]
            vaapi_enc,
            #[cfg(target_os = "macos")]
            vt_enc,
            #[cfg(target_os = "macos")]
            vt_dec,
            av1,
            h264,
            compact: CompactYuvCodec::new(),
            yuv_scratch: Vec::new(),
            hw_present,
            hw_misses: 0,
            hw_disabled: false,
        }
    }

    /// True once sustained hardware-encode misses disabled HW and forced CPU fallback.
    pub fn is_hw_disabled(&self) -> bool {
        self.hw_disabled
    }

    pub fn active_backend(&self) -> HwVideoBackend {
        self.backend
    }

    pub fn detected_hw_backend(&self) -> HwVideoBackend {
        self.detected_hw
    }

    pub fn is_hw_capable(&self) -> bool {
        matches!(
            self.backend,
            HwVideoBackend::MediaFoundation
                | HwVideoBackend::NvencNative
                | HwVideoBackend::AmdAmf
                | HwVideoBackend::IntelQsv
                | HwVideoBackend::VaApi
                | HwVideoBackend::VulkanVideo
                | HwVideoBackend::VideoToolbox
        ) || matches!(
            self.detected_hw,
            HwVideoBackend::NvencNative
                | HwVideoBackend::AmdAmf
                | HwVideoBackend::IntelQsv
                | HwVideoBackend::VaApi
                | HwVideoBackend::VulkanVideo
                | HwVideoBackend::VideoToolbox
        )
    }

    pub fn yuv_scratch_mut(&mut self) -> &mut Vec<u8> {
        &mut self.yuv_scratch
    }

    pub fn is_av1_decode_available(&self) -> bool {
        self.av1.is_available()
    }

    /// Encodes an RGBA frame using AV1 (hardware NVENC AV1 on RTX 40/50 GPUs -> pure-Rust `rav1e` CPU fallback).
    pub fn encode_av1_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        if is_hw_encode_enabled() {
            #[cfg(target_os = "windows")]
            {
                if let Some(enc) = self.nvenc_av1.as_mut()
                    && let Some(pkt) = enc.encode_rgba(w, h, rgba)
                {
                    return Some(pkt);
                }
            }
            #[cfg(not(target_os = "windows"))]
            let _ = (w, h, rgba);
        }
        if self.sw_av1.is_none() {
            self.sw_av1 = crate::av1::SoftwareAv1Encoder::new(w, h, 15);
        }
        self.sw_av1.as_mut()?.encode_rgba(w, h, rgba)
    }

    pub fn request_keyframe(&mut self) {
        #[cfg(target_os = "windows")]
        {
            if let Some(enc) = self.nvenc.as_mut() {
                enc.request_keyframe();
            }
            if let Some(enc) = self.nvenc_av1.as_mut() {
                enc.request_keyframe();
            }
        }
        crate::codec::VideoCodec::request_keyframe(&mut self.h264);
    }

    pub fn encode_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        if is_hw_encode_enabled() {
            if !self.hw_disabled && self.hw_present {
                if let Some(pkt) = self.encode_hw_rgba(w, h, rgba) {
                    self.hw_misses = 0;
                    return Some(pkt);
                }
                // No HW packet. At the native session size (192x144) this is normally
                // async encoder latency: skip this frame instead of ALSO CPU-encoding
                // it. Sustained misses mean a stuck/broken encoder: disable HW for
                // good and use the CPU path below. Other sizes (simulcast LOW layer)
                // skip HW entirely - sessions are fixed-size and must never be
                // recreated per frame on the caller thread.
                if (w & !1) == 192 && (h & !1) == 144 {
                    self.hw_misses += 1;
                    if self.hw_misses >= 10 {
                        // Sustained HW failure: disable HW permanently and fall
                        // through to the CPU encoder for THIS frame (no frame drop).
                        // hw_misses resets on every successful HW frame above.
                        self.hw_disabled = true;
                    } else {
                        // Brief async latency: skip this frame, HW produces next.
                        return None;
                    }
                }
            }
        } else if is_prefer_av1()
            && let Some(pkt) = self.encode_av1_rgba(w, h, rgba)
        {
            return Some(pkt);
        }
        if self.h264.is_encoder_available()
            && let Some(pkt) = self.h264.encode_rgba(w, h, rgba)
        {
            return Some(pkt);
        }
        self.compact.encode_rgba(w, h, rgba)
    }

    /// Single attempt on the hardware sessions created in new() (fixed 192x144).
    /// No encoder probing or (re)creation happens here: that work used to run on the
    /// game thread every frame and tank FPS whenever HW encode was enabled.
    #[allow(unused_variables)]
    fn encode_hw_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        // Default to HW H.264 so every client with built-in OpenH264 can decode without
        // requiring an external dav1d.dll. Only prefer HW AV1 when explicitly opted in.
        #[cfg(target_os = "windows")]
        if is_prefer_av1()
            && let Some(enc) = self.nvenc_av1.as_mut()
            && let Some(pkt) = enc.encode_rgba(w, h, rgba)
        {
            return Some(pkt);
        }
        #[cfg(target_os = "windows")]
        if let Some(enc) = self.nvenc.as_mut()
            && let Some(pkt) = enc.encode_rgba(w, h, rgba)
        {
            return Some(pkt);
        }
        #[cfg(target_os = "windows")]
        if let Some(enc) = self.amf_enc.as_mut()
            && let Some(pkt) = enc.encode_rgba(w, h, rgba)
        {
            return Some(pkt);
        }
        #[cfg(target_os = "windows")]
        if let Some(enc) = self.qsv_enc.as_mut()
            && let Some(pkt) = enc.encode_rgba(w, h, rgba)
        {
            return Some(pkt);
        }
        #[cfg(target_os = "windows")]
        if let Some(enc) = self.mf_enc.as_mut()
            && let Some(pkt) = enc.encode_rgba(w, h, rgba)
        {
            return Some(pkt);
        }
        #[cfg(target_os = "windows")]
        if !is_prefer_av1()
            && let Some(enc) = self.nvenc_av1.as_mut()
            && let Some(pkt) = enc.encode_rgba(w, h, rgba)
        {
            return Some(pkt);
        }
        #[cfg(target_os = "linux")]
        if let Some(enc) = self.linux_nvenc.as_mut()
            && let Some(pkt) = enc.encode_rgba(w, h, rgba)
        {
            return Some(pkt);
        }
        #[cfg(target_os = "linux")]
        if let Some(enc) = self.vaapi_enc.as_mut()
            && let Some(pkt) = enc.encode_rgba(w, h, rgba)
        {
            return Some(pkt);
        }
        #[cfg(target_os = "macos")]
        if let Some(enc) = self.vt_enc.as_mut()
            && let Some(pkt) = enc.encode_rgba(w, h, rgba)
        {
            return Some(pkt);
        }
        None
    }

    pub fn decode_to_rgba(&mut self, packet: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        if packet.first() == Some(&CompactYuvCodec::MAGIC) {
            return CompactYuvCodec::decode_to_rgba(packet);
        }
        if is_hw_decode_enabled() {
            #[cfg(target_os = "windows")]
            if let Some(dec) = self.mf_dec.as_mut()
                && let Some(frame) = dec.decode_to_rgba(packet)
            {
                return Some(frame);
            }
            #[cfg(target_os = "macos")]
            if let Some(dec) = self.vt_dec.as_mut()
                && let Some(frame) = dec.decode_to_rgba(packet)
            {
                return Some(frame);
            }
        }
        if is_prefer_av1_decode()
            && self.av1.is_available()
            && let Some(frame) = self.av1.decode_to_rgba(packet)
        {
            return Some(frame);
        }
        self.h264.decode_to_rgba(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hw_backend_detects_and_pipeline_roundtrips_with_fallback() {
        let _detected = detect_hw_backend();
        let mut pipe = VideoCodecPipeline::new();
        let (w, h) = (32u32, 32u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for px in rgba.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[30, 180, 90, 255]);
        }
        let pkt = pipe.encode_rgba(w, h, &rgba).expect("encode");
        let (dw, dh, decoded) = pipe.decode_to_rgba(&pkt).expect("decode");
        assert_eq!((dw, dh), (w, h));
        assert_eq!(decoded.len(), rgba.len());

        let mut yuv = Vec::new();
        rgba_to_yuv420_fast(w, h, &rgba, &mut yuv);
        assert_eq!(yuv.len(), (w * h * 3 / 2) as usize);
        let y_expected = ((66 * 30 + 129 * 180 + 25 * 90 + 128) >> 8) + 16;
        assert_eq!(yuv[0], y_expected as u8);

        let mut abgr = vec![0u8; rgba.len()];
        let written = yuv420_to_abgr_fast(w, h, &yuv, &mut abgr);
        assert_eq!(written, rgba.len());
        assert_eq!(abgr[3], 255);
        assert!((abgr[0] as i32 - 30).abs() <= 4);
        assert!((abgr[1] as i32 - 180).abs() <= 4);
        assert!((abgr[2] as i32 - 90).abs() <= 4);
    }
}
