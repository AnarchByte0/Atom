//! Native runtime-loaded NVIDIA NVENC driver integration (`nvEncodeAPI64.dll`).
//!
//! Loads the OS-installed NVIDIA display driver's `nvEncodeAPI64.dll` dynamically via
//! `libloading` — zero bundled proprietary DLLs, zero SDK link-time dependencies.
//! Negotiates the highest supported NVENC API version with `NvEncodeAPIGetMaxSupportedVersion`,
//! opens a D3D11 encode session with `nvEncOpenEncodeSessionEx`, initializes H.264 ultra-low-latency
//! encoding (`NV_ENC_PRESET_P1_GUID`), uploads NV12 `ID3D11Texture2D` surfaces, and returns
//! Annex-B H.264 bitstreams directly from GPU silicon.

use crate::mf_hw::rgba_to_nv12;
use libloading::Library;
use std::ffi::c_void;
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

pub const NV_ENC_SUCCESS: u32 = 0;
pub const NV_ENC_DEVICE_TYPE_DIRECTX: u32 = 0;
pub const NV_ENC_INPUT_RESOURCE_TYPE_DIRECTX: u32 = 0;
pub const NV_ENC_BUFFER_FORMAT_NV12: u32 = 0x1;
pub const NV_ENC_PIC_STRUCT_FRAME: u32 = 0x1;
pub const NV_ENC_PIC_FLAG_FORCEIDR: u32 = 0x2;
pub const NV_ENC_PIC_FLAG_OUTPUT_SPSPPS: u32 = 0x4;
pub const NV_ENC_TUNING_INFO_ULTRA_LOW_LATENCY: u32 = 3;

#[inline]
pub const fn nvencapi_version(major: u32, minor: u32) -> u32 {
    major | (minor << 24)
}

#[inline]
pub const fn nvencapi_struct_version(struct_ver: u32, major: u32, minor: u32) -> u32 {
    nvencapi_version(major, minor) | (struct_ver << 16) | (0x7 << 28)
}

#[inline]
pub const fn nvencapi_struct_version_ext(struct_ver: u32, major: u32, minor: u32) -> u32 {
    nvencapi_struct_version(struct_ver, major, minor) | (1u32 << 31)
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NvEncGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `NV_ENC_CODEC_H264_GUID` = `{6BC82762-4E63-4CA4-AA85-1E50F321F6BF}`
pub const NV_ENC_CODEC_H264_GUID: NvEncGuid = NvEncGuid {
    data1: 0x6bc8_2762,
    data2: 0x4e63,
    data3: 0x4ca4,
    data4: [0xaa, 0x85, 0x1e, 0x50, 0xf3, 0x21, 0xf6, 0xbf],
};

/// `NV_ENC_CODEC_AV1_GUID` = `{0A352289-0AA7-4759-862D-5D15CD16D254}`
pub const NV_ENC_CODEC_AV1_GUID: NvEncGuid = NvEncGuid {
    data1: 0x0a35_2289,
    data2: 0x0aa7,
    data3: 0x4759,
    data4: [0x86, 0x2d, 0x5d, 0x15, 0xcd, 0x16, 0xd2, 0x54],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NvencCodec {
    H264,
    Av1,
}

impl NvencCodec {
    const fn guid(self) -> NvEncGuid {
        match self {
            Self::H264 => NV_ENC_CODEC_H264_GUID,
            Self::Av1 => NV_ENC_CODEC_AV1_GUID,
        }
    }
}

/// `NV_ENC_PRESET_P1_GUID` (fastest / lowest latency) = `{FC0A8D3E-45F8-4CF8-80C7-298871590EBF}`
pub const NV_ENC_PRESET_P1_GUID: NvEncGuid = NvEncGuid {
    data1: 0xfc0a_8d3e,
    data2: 0x45f8,
    data3: 0x4cf8,
    data4: [0x80, 0xc7, 0x29, 0x88, 0x71, 0x59, 0x0e, 0xbf],
};

/// NV_ENC_H264_PROFILE_BASELINE_GUID = {0727BCAA-78C4-4C83-8C2F-EF3DFF267C6A}
pub const NV_ENC_H264_PROFILE_BASELINE_GUID: NvEncGuid = NvEncGuid {
    data1: 0x0727_bcaa,
    data2: 0x78c4,
    data3: 0x4c83,
    data4: [0x8c, 0x2f, 0xef, 0x3d, 0xff, 0x26, 0x7c, 0x6a],
};

#[repr(C)]
pub struct NvEncOpenEncodeSessionExParams {
    pub version: u32,
    pub device_type: u32,
    pub device: *mut c_void,
    pub reserved: *mut c_void,
    pub api_version: u32,
    pub reserved1: [u32; 253],
    pub reserved2: [*mut c_void; 64],
}

impl NvEncOpenEncodeSessionExParams {
    fn new(struct_ver: u32, api_version: u32, device: *mut c_void) -> Self {
        Self {
            version: struct_ver,
            device_type: NV_ENC_DEVICE_TYPE_DIRECTX,
            device,
            reserved: ptr::null_mut(),
            api_version,
            reserved1: [0u32; 253],
            reserved2: [ptr::null_mut(); 64],
        }
    }
}

#[repr(C)]
pub struct NvEncInitializeParams {
    pub version: u32,
    pub encode_guid: NvEncGuid,
    pub preset_guid: NvEncGuid,
    pub encode_width: u32,
    pub encode_height: u32,
    pub dar_width: u32,
    pub dar_height: u32,
    pub frame_rate_num: u32,
    pub frame_rate_den: u32,
    pub enable_encode_async: u32,
    pub enable_ptd: u32,
    pub bitfields: u32,
    pub priv_data_size: u32,
    pub reserved: u32,
    pub priv_data: *mut c_void,
    pub encode_config: *mut c_void,
    pub max_encode_width: u32,
    pub max_encode_height: u32,
    pub max_me_hint_counts_per_block: [u32; 8],
    pub tuning_info: u32,
    pub buffer_format: u32,
    pub num_state_buffers: u32,
    pub output_stats_level: u32,
    pub reserved1: [u32; 284],
    pub reserved2: [*mut c_void; 64],
}

impl NvEncInitializeParams {
    fn new(struct_ver: u32, width: u32, height: u32, fps: u32) -> Self {
        Self {
            version: struct_ver,
            encode_guid: NV_ENC_CODEC_H264_GUID,
            preset_guid: NV_ENC_PRESET_P1_GUID,
            encode_width: width,
            encode_height: height,
            dar_width: width,
            dar_height: height,
            frame_rate_num: fps.max(1),
            frame_rate_den: 1,
            enable_encode_async: 0,
            enable_ptd: 1,
            bitfields: 0,
            priv_data_size: 0,
            reserved: 0,
            priv_data: ptr::null_mut(),
            encode_config: ptr::null_mut(),
            max_encode_width: width,
            max_encode_height: height,
            max_me_hint_counts_per_block: [0; 8],
            tuning_info: NV_ENC_TUNING_INFO_ULTRA_LOW_LATENCY,
            buffer_format: 0,
            num_state_buffers: 0,
            output_stats_level: 0,
            reserved1: [0u32; 284],
            reserved2: [ptr::null_mut(); 64],
        }
    }
}

#[repr(C)]
pub struct NvEncCreateBitstreamBuffer {
    pub version: u32,
    pub size: u32,
    pub memory_heap: u32,
    pub reserved: u32,
    pub bitstream_buffer: *mut c_void,
    pub bitstream_buffer_ptr: *mut c_void,
    pub reserved1: [u32; 58],
    pub reserved2: [*mut c_void; 64],
}

#[repr(C)]
pub struct NvEncRegisterResource {
    pub version: u32,
    pub resource_type: u32,
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    pub sub_resource_index: u32,
    pub resource_to_register: *mut c_void,
    pub registered_resource: *mut c_void,
    pub buffer_format: u32,
    pub buffer_usage: u32,
    pub chroma_offset: [u32; 2],
    pub reserved1: [u32; 244],
    pub reserved2: [*mut c_void; 62],
}

#[repr(C)]
pub struct NvEncMapInputResource {
    pub version: u32,
    pub sub_resource_index: u32,
    pub input_resource: *mut c_void,
    pub registered_resource: *mut c_void,
    pub mapped_resource: *mut c_void,
    pub mapped_buffer_format: u32,
    pub reserved1: [u32; 251],
    pub reserved2: [*mut c_void; 63],
}

#[repr(C)]
pub struct NvEncPicParams {
    pub version: u32,
    pub input_width: u32,
    pub input_height: u32,
    pub input_pitch: u32,
    pub encode_pic_flags: u32,
    pub frame_idx: u32,
    pub input_time_stamp: u64,
    pub input_duration: u64,
    pub input_buffer: *mut c_void,
    pub output_bitstream: *mut c_void,
    pub completion_event: *mut c_void,
    pub buffer_fmt: u32,
    pub picture_struct: u32,
    pub picture_type: u32,
    pub codec_pic_params: [u8; 1024],
    pub reserved_bytes: [u8; 2048],
}

#[repr(C)]
pub struct NvEncLockBitstream {
    pub version: u32,
    pub flags: u32,
    pub output_bitstream: *mut c_void,
    pub slice_offsets: *mut u32,
    pub frame_idx: u32,
    pub hw_encode_status: u32,
    pub num_slices: u32,
    pub bitstream_size_in_bytes: u32,
    pub output_time_stamp: u64,
    pub output_duration: u64,
    pub bitstream_buffer_ptr: *mut c_void,
    pub picture_type: u32,
    pub picture_struct: u32,
    pub frame_avg_qp: u32,
    pub frame_satd: u32,
    pub ltr_frame_idx: u32,
    pub ltr_frame_bitmap: u32,
    pub temporal_id: u32,
    pub intra_mb_count: u32,
    pub inter_mb_count: u32,
    pub average_mv_x: i32,
    pub average_mv_y: i32,
    pub alpha_layer_size_in_bytes: u32,
    pub output_stats_ptr_size: u32,
    pub reserved: u32,
    pub output_stats_ptr: *mut c_void,
    pub frame_idx_display: u32,
    pub reserved1: [u32; 219],
    pub reserved2: [*mut c_void; 63],
    pub reserved_internal: [u32; 8],
}

#[repr(C)]
pub struct NvEncPresetConfig {
    pub version: u32,
    pub reserved: u32,
    pub preset_cfg: [u8; 4096],
    pub reserved1: [u32; 256],
    pub reserved2: [*mut c_void; 64],
}

type FnGetPresetConfig =
    unsafe extern "system" fn(*mut c_void, NvEncGuid, NvEncGuid, *mut NvEncPresetConfig) -> u32;
type FnGetPresetConfigEx = unsafe extern "system" fn(
    *mut c_void,
    NvEncGuid,
    NvEncGuid,
    u32,
    *mut NvEncPresetConfig,
) -> u32;
type FnGetLastErrorString = unsafe extern "system" fn(*mut c_void) -> *const std::ffi::c_char;
type FnInitEncoder = unsafe extern "system" fn(*mut c_void, *mut NvEncInitializeParams) -> u32;
type FnCreateBitstream =
    unsafe extern "system" fn(*mut c_void, *mut NvEncCreateBitstreamBuffer) -> u32;
type FnDestroyBitstream = unsafe extern "system" fn(*mut c_void, *mut c_void) -> u32;
type FnEncodePicture = unsafe extern "system" fn(*mut c_void, *mut NvEncPicParams) -> u32;
type FnLockBitstream = unsafe extern "system" fn(*mut c_void, *mut NvEncLockBitstream) -> u32;
type FnUnlockBitstream = unsafe extern "system" fn(*mut c_void, *mut c_void) -> u32;
type FnMapInput = unsafe extern "system" fn(*mut c_void, *mut NvEncMapInputResource) -> u32;
type FnUnmapInput = unsafe extern "system" fn(*mut c_void, *mut c_void) -> u32;
type FnDestroyEncoder = unsafe extern "system" fn(*mut c_void) -> u32;
type FnOpenSessionEx =
    unsafe extern "system" fn(*mut NvEncOpenEncodeSessionExParams, *mut *mut c_void) -> u32;
type FnRegisterResource =
    unsafe extern "system" fn(*mut c_void, *mut NvEncRegisterResource) -> u32;
type FnUnregisterResource = unsafe extern "system" fn(*mut c_void, *mut c_void) -> u32;

/// Minimal `#[repr(C)]` layout matching `NV_ENCODE_API_FUNCTION_LIST` (v11–v13 ABI).
#[repr(C)]
pub struct NvEncodeApiFunctionList {
    pub version: u32,
    pub reserved: u32,
    pub nv_enc_open_encode_session: *mut c_void,
    pub nv_enc_get_encode_guid_count: *mut c_void,
    pub nv_enc_get_encode_profile_guid_count: *mut c_void,
    pub nv_enc_get_encode_profile_guids: *mut c_void,
    pub nv_enc_get_encode_guids: *mut c_void,
    pub nv_enc_get_input_format_count: *mut c_void,
    pub nv_enc_get_input_formats: *mut c_void,
    pub nv_enc_get_encode_caps: *mut c_void,
    pub nv_enc_get_encode_preset_count: *mut c_void,
    pub nv_enc_get_encode_preset_guids: *mut c_void,
    pub nv_enc_get_encode_preset_config: Option<FnGetPresetConfig>,
    pub nv_enc_initialize_encoder: Option<FnInitEncoder>,
    pub nv_enc_create_input_buffer: *mut c_void,
    pub nv_enc_destroy_input_buffer: *mut c_void,
    pub nv_enc_create_bitstream_buffer: Option<FnCreateBitstream>,
    pub nv_enc_destroy_bitstream_buffer: Option<FnDestroyBitstream>,
    pub nv_enc_encode_picture: Option<FnEncodePicture>,
    pub nv_enc_lock_bitstream: Option<FnLockBitstream>,
    pub nv_enc_unlock_bitstream: Option<FnUnlockBitstream>,
    pub nv_enc_lock_input_buffer: *mut c_void,
    pub nv_enc_unlock_input_buffer: *mut c_void,
    pub nv_enc_get_encode_stats: *mut c_void,
    pub nv_enc_get_sequence_params: *mut c_void,
    pub nv_enc_register_async_event: *mut c_void,
    pub nv_enc_unregister_async_event: *mut c_void,
    pub nv_enc_map_input_resource: Option<FnMapInput>,
    pub nv_enc_unmap_input_resource: Option<FnUnmapInput>,
    pub nv_enc_destroy_encoder: Option<FnDestroyEncoder>,
    pub nv_enc_invalidate_ref_frames: *mut c_void,
    pub nv_enc_open_encode_session_ex: Option<FnOpenSessionEx>,
    pub nv_enc_register_resource: Option<FnRegisterResource>,
    pub nv_enc_unregister_resource: Option<FnUnregisterResource>,
    pub nv_enc_reconfigure_encoder: *mut c_void,
    pub reserved1_fn: *mut c_void,
    pub nv_enc_create_mv_buffer: *mut c_void,
    pub nv_enc_destroy_mv_buffer: *mut c_void,
    pub nv_enc_run_motion_estimation_only: *mut c_void,
    pub nv_enc_get_last_error_string: Option<FnGetLastErrorString>,
    pub nv_enc_set_io_cuda_streams: *mut c_void,
    pub nv_enc_get_encode_preset_config_ex: Option<FnGetPresetConfigEx>,
    pub nv_enc_get_sequence_param_ex: *mut c_void,
    pub reserved_ptrs: [*mut c_void; 242],
}

impl NvEncodeApiFunctionList {
    pub fn zeroed(version: u32) -> Self {
        Self {
            version,
            reserved: 0,
            nv_enc_open_encode_session: ptr::null_mut(),
            nv_enc_get_encode_guid_count: ptr::null_mut(),
            nv_enc_get_encode_profile_guid_count: ptr::null_mut(),
            nv_enc_get_encode_profile_guids: ptr::null_mut(),
            nv_enc_get_encode_guids: ptr::null_mut(),
            nv_enc_get_input_format_count: ptr::null_mut(),
            nv_enc_get_input_formats: ptr::null_mut(),
            nv_enc_get_encode_caps: ptr::null_mut(),
            nv_enc_get_encode_preset_count: ptr::null_mut(),
            nv_enc_get_encode_preset_guids: ptr::null_mut(),
            nv_enc_get_encode_preset_config: None,
            nv_enc_initialize_encoder: None,
            nv_enc_create_input_buffer: ptr::null_mut(),
            nv_enc_destroy_input_buffer: ptr::null_mut(),
            nv_enc_create_bitstream_buffer: None,
            nv_enc_destroy_bitstream_buffer: None,
            nv_enc_encode_picture: None,
            nv_enc_lock_bitstream: None,
            nv_enc_unlock_bitstream: None,
            nv_enc_lock_input_buffer: ptr::null_mut(),
            nv_enc_unlock_input_buffer: ptr::null_mut(),
            nv_enc_get_encode_stats: ptr::null_mut(),
            nv_enc_get_sequence_params: ptr::null_mut(),
            nv_enc_register_async_event: ptr::null_mut(),
            nv_enc_unregister_async_event: ptr::null_mut(),
            nv_enc_map_input_resource: None,
            nv_enc_unmap_input_resource: None,
            nv_enc_destroy_encoder: None,
            nv_enc_invalidate_ref_frames: ptr::null_mut(),
            nv_enc_open_encode_session_ex: None,
            nv_enc_register_resource: None,
            nv_enc_unregister_resource: None,
            nv_enc_reconfigure_encoder: ptr::null_mut(),
            reserved1_fn: ptr::null_mut(),
            nv_enc_create_mv_buffer: ptr::null_mut(),
            nv_enc_destroy_mv_buffer: ptr::null_mut(),
            nv_enc_run_motion_estimation_only: ptr::null_mut(),
            nv_enc_get_last_error_string: None,
            nv_enc_set_io_cuda_streams: ptr::null_mut(),
            nv_enc_get_encode_preset_config_ex: None,
            nv_enc_get_sequence_param_ex: ptr::null_mut(),
            reserved_ptrs: [ptr::null_mut(); 242],
        }
    }
}

/// Detected NVIDIA driver NVENC API version after successful `NvEncodeAPICreateInstance`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NvencDriverInfo {
    pub driver_max_major: u32,
    pub driver_max_minor: u32,
    pub active_major: u32,
    pub active_minor: u32,
}

type FnGetMaxVersion = unsafe extern "system" fn(*mut u32) -> u32;
type FnCreateInstance = unsafe extern "system" fn(*mut NvEncodeApiFunctionList) -> u32;

fn load_nvenc_api() -> Option<(Library, NvEncodeApiFunctionList, NvencDriverInfo)> {
    unsafe {
        let lib = Library::new("nvEncodeAPI64.dll").ok()?;
        let get_max: libloading::Symbol<'_, FnGetMaxVersion> =
            lib.get(b"NvEncodeAPIGetMaxSupportedVersion\0").ok()?;
        let create_inst: libloading::Symbol<'_, FnCreateInstance> =
            lib.get(b"NvEncodeAPICreateInstance\0").ok()?;

        let mut max_ver: u32 = 0;
        if get_max(&mut max_ver) != NV_ENC_SUCCESS {
            return None;
        }
        let max_major = max_ver >> 4;
        let max_minor = max_ver & 0xF;

        let candidates = [
            (max_major, max_minor),
            (13, 0),
            (12, 2),
            (12, 1),
            (12, 0),
            (11, 1),
        ];

        for (maj, min) in candidates {
            if (maj, min) > (max_major, max_minor) {
                continue;
            }
            let struct_ver = nvencapi_struct_version(2, maj, min);
            let mut fns = NvEncodeApiFunctionList::zeroed(struct_ver);
            if create_inst(&mut fns) == NV_ENC_SUCCESS
                && fns.nv_enc_open_encode_session_ex.is_some()
                && fns.nv_enc_destroy_encoder.is_some()
            {
                let info = NvencDriverInfo {
                    driver_max_major: max_major,
                    driver_max_minor: max_minor,
                    active_major: maj,
                    active_minor: min,
                };
                return Some((lib, fns, info));
            }
        }
        None
    }
}

/// Dynamically loads the system `nvEncodeAPI64.dll` and initializes the native NVENC function table.
pub fn probe_nvenc_driver() -> Option<NvencDriverInfo> {
    load_nvenc_api().map(|(_, _, info)| info)
}

fn create_d3d11_device() -> Option<ID3D11Device> {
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
        Some(device)
    }
}

/// Live hardware H.264 encoder powered directly by the OS NVIDIA `nvEncodeAPI64.dll` driver.
pub struct NvencHardwareEncoder {
    _lib: Library,
    fns: NvEncodeApiFunctionList,
    info: NvencDriverInfo,
    device: ID3D11Device,
    encoder: *mut c_void,
    bitstream_buf: *mut c_void,
    width: u32,
    height: u32,
    frame_idx: u32,
    force_idr: bool,
    nv12_scratch: Vec<u8>,
}

unsafe impl Send for NvencHardwareEncoder {}

impl NvencHardwareEncoder {
    pub fn new(width: u32, height: u32, fps: u32) -> Option<Self> {
        Self::new_with_codec(width, height, fps, NvencCodec::H264)
    }

    pub fn new_av1(width: u32, height: u32, fps: u32) -> Option<Self> {
        Self::new_with_codec(width, height, fps, NvencCodec::Av1)
    }

    pub fn new_with_codec(width: u32, height: u32, fps: u32, codec: NvencCodec) -> Option<Self> {
        let codec_guid = codec.guid();
        let width = (width & !1).max(16);
        let height = (height & !1).max(16);
        let fps = fps.max(1);
        let (lib, fns, info) = load_nvenc_api()?;
        let device = create_d3d11_device()?;

        let open_fn = fns.nv_enc_open_encode_session_ex?;
        let init_fn = fns.nv_enc_initialize_encoder?;
        let create_bs_fn = fns.nv_enc_create_bitstream_buffer?;

        let api_ver = nvencapi_version(info.active_major, info.active_minor);
        let mut session_params = NvEncOpenEncodeSessionExParams::new(
            nvencapi_struct_version(1, info.active_major, info.active_minor),
            api_ver,
            device.as_raw(),
        );
        let mut encoder: *mut c_void = ptr::null_mut();
        let rc = unsafe { open_fn(&mut session_params, &mut encoder) };
        if rc != NV_ENC_SUCCESS || encoder.is_null() {
            return None;
        }

        let mut init_params = NvEncInitializeParams::new(
            nvencapi_struct_version_ext(7, info.active_major, info.active_minor),
            width,
            height,
            fps,
        );
        init_params.encode_guid = codec_guid;
        let mut preset_cfg = NvEncPresetConfig {
            version: nvencapi_struct_version_ext(5, info.active_major, info.active_minor),
            reserved: 0,
            preset_cfg: [0u8; 4096],
            reserved1: [0u32; 256],
            reserved2: [ptr::null_mut(); 64],
        };
        let mut got_preset = false;
        if let Some(get_preset_ex) = fns.nv_enc_get_encode_preset_config_ex {
            let cfg_ver = nvencapi_struct_version_ext(9, info.active_major, info.active_minor);
            for (pv, cv) in [
                (5u32, cfg_ver),
                (5, nvencapi_struct_version_ext(8, info.active_major, info.active_minor)),
                (4, nvencapi_struct_version_ext(7, info.active_major, info.active_minor)),
            ] {
                preset_cfg.version = nvencapi_struct_version_ext(pv, info.active_major, info.active_minor);
                preset_cfg.preset_cfg[0..4].copy_from_slice(&cv.to_ne_bytes());
                let prc = unsafe {
                    get_preset_ex(
                        encoder,
                        codec_guid,
                        NV_ENC_PRESET_P1_GUID,
                        NV_ENC_TUNING_INFO_ULTRA_LOW_LATENCY,
                        &mut preset_cfg,
                    )
                };
                if prc == NV_ENC_SUCCESS {
                    got_preset = true;
                    break;
                }
            }
        }
        if !got_preset
            && let Some(get_preset) = fns.nv_enc_get_encode_preset_config
        {
            let prc = unsafe {
                get_preset(
                    encoder,
                    codec_guid,
                    NV_ENC_PRESET_P1_GUID,
                    &mut preset_cfg,
                )
            };
            if prc == NV_ENC_SUCCESS {
                got_preset = true;
            }
        }
        if got_preset {
            // Patch the driver-populated preset blob in-place (keeps valid chromaFormatIDC=1
            // and codecConfig while enforcing CBR bitrate cap, I/P-only GOP, and Baseline profile).
            let put32 = |cfg: &mut [u8; 4096], off: usize, val: u32| {
                cfg[off..off + 4].copy_from_slice(&val.to_le_bytes());
            };
            put32(&mut preset_cfg.preset_cfg, 20, 30); // gopLength
            put32(&mut preset_cfg.preset_cfg, 24, 1); // frameIntervalP: I/P only, no B-frames
            put32(&mut preset_cfg.preset_cfg, 44, 2); // rcParams.rateControlMode = CBR
            put32(&mut preset_cfg.preset_cfg, 60, 180_000); // rcParams.averageBitRate (180 kbps)
            put32(&mut preset_cfg.preset_cfg, 64, 240_000); // rcParams.maxBitRate (240 kbps)
            put32(&mut preset_cfg.preset_cfg, 68, 180_000); // rcParams.vbvBufferSize
            put32(&mut preset_cfg.preset_cfg, 72, 180_000); // rcParams.vbvInitialDelay
            if matches!(codec, NvencCodec::H264) {
                let g = NV_ENC_H264_PROFILE_BASELINE_GUID;
                preset_cfg.preset_cfg[4..8].copy_from_slice(&g.data1.to_le_bytes());
                preset_cfg.preset_cfg[8..10].copy_from_slice(&g.data2.to_le_bytes());
                preset_cfg.preset_cfg[10..12].copy_from_slice(&g.data3.to_le_bytes());
                preset_cfg.preset_cfg[12..20].copy_from_slice(&g.data4);
            }
            init_params.encode_config = preset_cfg.preset_cfg.as_mut_ptr() as *mut c_void;
        }
        let rc = unsafe { init_fn(encoder, &mut init_params) };
        if rc != NV_ENC_SUCCESS {
            #[cfg(test)]
            {
                let msg = fns
                    .nv_enc_get_last_error_string
                    .and_then(|f| unsafe {
                        let p = f(encoder);
                        if p.is_null() {
                            None
                        } else {
                            Some(std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned())
                        }
                    })
                    .unwrap_or_default();
                eprintln!(
                    "[nvenc_native] nvEncInitializeEncoder rc={rc} err={msg:?}"
                );
            }
            if let Some(destroy_fn) = fns.nv_enc_destroy_encoder {
                unsafe { let _ = destroy_fn(encoder); }
            }
            return None;
        }

        let mut bs = NvEncCreateBitstreamBuffer {
            version: nvencapi_struct_version(1, info.active_major, info.active_minor),
            size: 0,
            memory_heap: 0,
            reserved: 0,
            bitstream_buffer: ptr::null_mut(),
            bitstream_buffer_ptr: ptr::null_mut(),
            reserved1: [0; 58],
            reserved2: [ptr::null_mut(); 64],
        };
        let rc = unsafe { create_bs_fn(encoder, &mut bs) };
        if rc != NV_ENC_SUCCESS || bs.bitstream_buffer.is_null() {
            if let Some(destroy_fn) = fns.nv_enc_destroy_encoder {
                unsafe { let _ = destroy_fn(encoder); }
            }
            return None;
        }

        Some(Self {
            _lib: lib,
            fns,
            info,
            device,
            encoder,
            bitstream_buf: bs.bitstream_buffer,
            width,
            height,
            frame_idx: 0,
            force_idr: true,
            nv12_scratch: Vec::new(),
        })
    }

    pub fn driver_info(&self) -> NvencDriverInfo {
        self.info
    }

    pub fn request_keyframe(&mut self) {
        self.force_idr = true;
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

        let reg_fn = self.fns.nv_enc_register_resource?;
        let unreg_fn = self.fns.nv_enc_unregister_resource?;
        let map_fn = self.fns.nv_enc_map_input_resource?;
        let unmap_fn = self.fns.nv_enc_unmap_input_resource?;
        let enc_fn = self.fns.nv_enc_encode_picture?;
        let lock_fn = self.fns.nv_enc_lock_bitstream?;
        let unlock_fn = self.fns.nv_enc_unlock_bitstream?;

        unsafe {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_NV12,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            let init_data = D3D11_SUBRESOURCE_DATA {
                pSysMem: self.nv12_scratch.as_ptr() as *const _,
                SysMemPitch: w,
                SysMemSlicePitch: 0,
            };
            let mut tex: Option<ID3D11Texture2D> = None;
            self.device.CreateTexture2D(&desc, Some(&init_data), Some(&mut tex)).ok()?;
            let tex = tex?;

            let mut reg = NvEncRegisterResource {
                version: nvencapi_struct_version(5, self.info.active_major, self.info.active_minor),
                resource_type: NV_ENC_INPUT_RESOURCE_TYPE_DIRECTX,
                width: w,
                height: h,
                pitch: w,
                sub_resource_index: 0,
                resource_to_register: tex.as_raw(),
                registered_resource: ptr::null_mut(),
                buffer_format: NV_ENC_BUFFER_FORMAT_NV12,
                buffer_usage: 0,
                chroma_offset: [0; 2],
                reserved1: [0; 244],
                reserved2: [ptr::null_mut(); 62],
            };
            if reg_fn(self.encoder, &mut reg) != NV_ENC_SUCCESS || reg.registered_resource.is_null() {
                return None;
            }

            let mut map = NvEncMapInputResource {
                version: nvencapi_struct_version(4, self.info.active_major, self.info.active_minor),
                sub_resource_index: 0,
                input_resource: ptr::null_mut(),
                registered_resource: reg.registered_resource,
                mapped_resource: ptr::null_mut(),
                mapped_buffer_format: 0,
                reserved1: [0; 251],
                reserved2: [ptr::null_mut(); 63],
            };
            if map_fn(self.encoder, &mut map) != NV_ENC_SUCCESS || map.mapped_resource.is_null() {
                let _ = unreg_fn(self.encoder, reg.registered_resource);
                return None;
            }

            let flags = if self.frame_idx == 0 || self.force_idr || self.frame_idx.is_multiple_of(30) {
                NV_ENC_PIC_FLAG_FORCEIDR | NV_ENC_PIC_FLAG_OUTPUT_SPSPPS
            } else {
                0
            };
            let mut pic = NvEncPicParams {
                version: nvencapi_struct_version_ext(7, self.info.active_major, self.info.active_minor),
                input_width: w,
                input_height: h,
                input_pitch: w,
                encode_pic_flags: flags,
                frame_idx: self.frame_idx,
                input_time_stamp: self.frame_idx as u64,
                input_duration: 1,
                input_buffer: map.mapped_resource,
                output_bitstream: self.bitstream_buf,
                completion_event: ptr::null_mut(),
                buffer_fmt: map.mapped_buffer_format,
                picture_struct: NV_ENC_PIC_STRUCT_FRAME,
                picture_type: 0,
                codec_pic_params: [0u8; 1024],
                reserved_bytes: [0u8; 2048],
            };
            self.frame_idx += 1;

            let enc_rc = enc_fn(self.encoder, &mut pic);
            if enc_rc == NV_ENC_SUCCESS {
                // Only consume the forced-IDR request once the picture was accepted;
                // a failed encode must retry the IDR on the next frame.
                self.force_idr = false;
            }
            let mut output = None;
            if enc_rc == NV_ENC_SUCCESS {
                let mut lock = NvEncLockBitstream {
                    version: nvencapi_struct_version_ext(2, self.info.active_major, self.info.active_minor),
                    flags: 0,
                    output_bitstream: self.bitstream_buf,
                    slice_offsets: ptr::null_mut(),
                    frame_idx: 0,
                    hw_encode_status: 0,
                    num_slices: 0,
                    bitstream_size_in_bytes: 0,
                    output_time_stamp: 0,
                    output_duration: 0,
                    bitstream_buffer_ptr: ptr::null_mut(),
                    picture_type: 0,
                    picture_struct: 0,
                    frame_avg_qp: 0,
                    frame_satd: 0,
                    ltr_frame_idx: 0,
                    ltr_frame_bitmap: 0,
                    temporal_id: 0,
                    intra_mb_count: 0,
                    inter_mb_count: 0,
                    average_mv_x: 0,
                    average_mv_y: 0,
                    alpha_layer_size_in_bytes: 0,
                    output_stats_ptr_size: 0,
                    reserved: 0,
                    output_stats_ptr: ptr::null_mut(),
                    frame_idx_display: 0,
                    reserved1: [0; 219],
                    reserved2: [ptr::null_mut(); 63],
                    reserved_internal: [0; 8],
                };
                if lock_fn(self.encoder, &mut lock) == NV_ENC_SUCCESS
                    && !lock.bitstream_buffer_ptr.is_null()
                    && lock.bitstream_size_in_bytes > 0
                {
                    let slice = std::slice::from_raw_parts(
                        lock.bitstream_buffer_ptr as *const u8,
                        lock.bitstream_size_in_bytes as usize,
                    );
                    output = Some(slice.to_vec());
                    let _ = unlock_fn(self.encoder, self.bitstream_buf);
                }
            }

            let _ = unmap_fn(self.encoder, map.mapped_resource);
            let _ = unreg_fn(self.encoder, reg.registered_resource);
            output
        }
    }
}

impl Drop for NvencHardwareEncoder {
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvenc_native_driver_probe_and_instance() {
        let Some(info) = probe_nvenc_driver() else {
            eprintln!("[nvenc_native] nvEncodeAPI64.dll not available — skipping.");
            return;
        };
        eprintln!(
            "[nvenc_native] Loaded native driver NVENC API {}.{} (active struct {}.{}, function table OK)",
            info.driver_max_major, info.driver_max_minor, info.active_major, info.active_minor
        );
        assert!(info.active_major >= 11);
    }

    #[test]
    fn nvenc_native_h264_encode_live_rtx5070() {
        let Some(mut enc) = NvencHardwareEncoder::new(256, 144, 15) else {
            eprintln!("[nvenc_native] Hardware encode session unavailable — skipping.");
            return;
        };
        let (w, h) = (256u32, 144u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let mut dec = crate::codec::OpenH264Codec::new();
        let mut total_bytes = 0usize;
        let mut sps_profile: Option<u8> = None;
        for frame in 0..11u32 {
            // Webcam-like moving colored blocks with mild ±6 sensor noise.
            let mut state = 0x2545_f491u32 ^ frame.wrapping_mul(0x9e37_79b9);
            for y in 0..h {
                for x in 0..w {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    let n = ((state >> 24) as i32 % 13) - 6;
                    let block = ((x + frame * 8) / 32 + (y + frame * 4) / 24) % 4;
                    let (br, bg, bb) = match block {
                        0 => (185i32, 140i32, 115i32),
                        1 => (65i32, 110i32, 165i32),
                        2 => (90i32, 155i32, 95i32),
                        _ => (145i32, 145i32, 155i32),
                    };
                    let idx = ((y * w + x) * 4) as usize;
                    rgba[idx] = (br + n).clamp(0, 255) as u8;
                    rgba[idx + 1] = (bg + n).clamp(0, 255) as u8;
                    rgba[idx + 2] = (bb + n).clamp(0, 255) as u8;
                    rgba[idx + 3] = 255;
                }
            }
            let pkt = enc.encode_rgba(w, h, &rgba).unwrap_or_else(|| {
                panic!(
                    "nvEncEncodePicture returned None on frame {frame} (driver {}.{})",
                    enc.driver_info().active_major,
                    enc.driver_info().active_minor
                )
            });
            assert!(
                pkt.starts_with(&[0, 0, 0, 1]) || pkt.starts_with(&[0, 0, 1]),
                "frame {frame}: expected Annex-B start code, got {:?}",
                &pkt[..pkt.len().min(8)]
            );
            if sps_profile.is_none() {
                for i in 0..pkt.len().saturating_sub(6) {
                    if pkt[i..i + 4] == [0, 0, 0, 1] && (pkt[i + 4] & 0x1f) == 7 {
                        sps_profile = Some(pkt[i + 5]);
                        break;
                    }
                }
            }
            total_bytes += pkt.len();
            eprintln!("[nvenc_native] frame {frame}: {} bytes", pkt.len());
            let (dw, dh, decoded_rgba) = dec
                .decode_to_rgba(&pkt)
                .expect("OpenH264 must decode every NVENC frame");
            assert_eq!((dw, dh), (w, h));
            assert_eq!(decoded_rgba.len(), rgba.len());
        }
        // 11 frames at the encoder's 15 fps -> window-average bitrate.
        let avg_kbps = (total_bytes as f64) * 8.0 * 15.0 / 11.0 / 1000.0;
        eprintln!(
            "[nvenc_native] 11 frames total={total_bytes}B avg={avg_kbps:.1}kbps@15fps sps_profile={sps_profile:?}"
        );
        assert!(
            avg_kbps <= 220.0,
            "NVENC bitrate {avg_kbps:.1} kbps exceeds 220 kbps budget"
        );
    }

    #[test]
    fn nvenc_native_av1_encode_live_rtx5070() {
        let Some(mut enc) = NvencHardwareEncoder::new_av1(256, 144, 15) else {
            eprintln!("[nvenc_native] Hardware AV1 encoder unavailable on this GPU — skipping.");
            return;
        };
        let mut rgba = vec![0u8; 256 * 144 * 4];
        for px in rgba.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[65, 195, 110, 255]);
        }
        let pkt = enc
            .encode_rgba(256, 144, &rgba)
            .expect("RTX 5070 NVENC AV1 must emit OBU bitstream bytes");
        assert!(!pkt.is_empty());
        eprintln!(
            "[nvenc_native] REAL GPU NVENC AV1 encoded 256x144 frame: {} bytes (API {}.{})!",
            pkt.len(),
            enc.driver_info().active_major,
            enc.driver_info().active_minor
        );
    }
}
