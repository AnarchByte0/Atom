//! Zero-build-dependency runtime Vulkan Video (`VK_KHR_video_encode_queue` /
//! `VK_KHR_video_decode_queue` on Windows/Linux) and `VideoToolbox.framework` (macOS) probing.
//! Uses `libloading` to dynamically inspect real GPU queue family flags without requiring
//! the Vulkan SDK at compile time, keeping all 8 CI targets green.

#[cfg(any(target_os = "windows", target_os = "linux"))]
use std::ffi::{c_char, c_void};
#[cfg(target_os = "macos")]
use std::path::Path;

/// Result of probing host hardware video acceleration libraries and GPU queues.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HwProbeResult {
    pub vulkan_loader_present: bool,
    pub videotoolbox_present: bool,
    pub vulkan_video_decode_queue: bool,
    pub vulkan_video_encode_queue: bool,
    pub h264_hw_enc: bool,
    pub h264_hw_dec: bool,
    pub av1_hw_enc: bool,
    pub av1_hw_dec: bool,
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
mod vk_abi {
    use super::*;

    pub const VK_STRUCTURE_TYPE_APPLICATION_INFO: u32 = 0;
    pub const VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO: u32 = 1;
    pub const VK_SUCCESS: i32 = 0;
    pub const VK_QUEUE_VIDEO_DECODE_BIT_KHR: u32 = 0x0000_0020;
    pub const VK_QUEUE_VIDEO_ENCODE_BIT_KHR: u32 = 0x0000_0040;
    pub const VK_API_VERSION_1_3: u32 = (1 << 22) | (3 << 12);

    pub type VkInstance = *mut c_void;
    pub type VkPhysicalDevice = *mut c_void;
    pub type VkResult = i32;

    #[repr(C)]
    pub struct VkApplicationInfo {
        pub s_type: u32,
        pub p_next: *const c_void,
        pub p_application_name: *const c_char,
        pub application_version: u32,
        pub p_engine_name: *const c_char,
        pub engine_version: u32,
        pub api_version: u32,
    }

    #[repr(C)]
    pub struct VkInstanceCreateInfo {
        pub s_type: u32,
        pub p_next: *const c_void,
        pub flags: u32,
        pub p_application_info: *const VkApplicationInfo,
        pub enabled_layer_count: u32,
        pub pp_enabled_layer_names: *const *const c_char,
        pub enabled_extension_count: u32,
        pub pp_enabled_extension_names: *const *const c_char,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct VkExtent3D {
        pub width: u32,
        pub height: u32,
        pub depth: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct VkQueueFamilyProperties {
        pub queue_flags: u32,
        pub queue_count: u32,
        pub timestamp_valid_bits: u32,
        pub min_image_transfer_granularity: VkExtent3D,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct VkExtensionProperties {
        pub extension_name: [c_char; 256],
        pub spec_version: u32,
    }

    impl Default for VkExtensionProperties {
        fn default() -> Self {
            Self {
                extension_name: [0; 256],
                spec_version: 0,
            }
        }
    }

    pub type PfnVkCreateInstance =
        unsafe extern "C" fn(*const VkInstanceCreateInfo, *const c_void, *mut VkInstance) -> VkResult;
    pub type PfnVkDestroyInstance = unsafe extern "C" fn(VkInstance, *const c_void);
    pub type PfnVkEnumeratePhysicalDevices =
        unsafe extern "C" fn(VkInstance, *mut u32, *mut VkPhysicalDevice) -> VkResult;
    pub type PfnVkGetPhysicalDeviceQueueFamilyProperties =
        unsafe extern "C" fn(VkPhysicalDevice, *mut u32, *mut VkQueueFamilyProperties);
    pub type PfnVkEnumerateDeviceExtensionProperties = unsafe extern "C" fn(
        VkPhysicalDevice,
        *const c_char,
        *mut u32,
        *mut VkExtensionProperties,
    ) -> VkResult;
}

/// Probes host hardware video APIs and dynamically inspects Vulkan Video queue flags.
pub fn probe_hw_video() -> HwProbeResult {
    #[cfg(target_os = "windows")]
    {
        probe_vulkan_queues(&[
            "vulkan-1.dll",
            r"C:\Windows\System32\vulkan-1.dll",
        ])
    }
    #[cfg(target_os = "linux")]
    {
        probe_vulkan_queues(&[
            "libvulkan.so.1",
            "/usr/lib/x86_64-linux-gnu/libvulkan.so.1",
            "/usr/lib/aarch64-linux-gnu/libvulkan.so.1",
            "/usr/lib64/libvulkan.so.1",
            "/usr/lib/libvulkan.so.1",
        ])
    }
    #[cfg(target_os = "macos")]
    {
        let vt = Path::new("/System/Library/Frameworks/VideoToolbox.framework").exists();
        HwProbeResult {
            vulkan_loader_present: false,
            videotoolbox_present: vt,
            vulkan_video_decode_queue: false,
            vulkan_video_encode_queue: false,
            h264_hw_enc: false,
            h264_hw_dec: vt,
            av1_hw_enc: false,
            av1_hw_dec: false,
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        HwProbeResult::default()
    }
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn probe_vulkan_queues(candidates: &[&str]) -> HwProbeResult {
    let mut res = HwProbeResult::default();
    let lib = candidates
        .iter()
        .find_map(|name| unsafe { libloading::Library::new(name) }.ok());
    let Some(lib) = lib else {
        return res;
    };
    res.vulkan_loader_present = true;

    unsafe {
        let Ok(vk_create_instance) =
            lib.get::<vk_abi::PfnVkCreateInstance>(b"vkCreateInstance\0")
        else {
            return res;
        };
        let Ok(vk_destroy_instance) =
            lib.get::<vk_abi::PfnVkDestroyInstance>(b"vkDestroyInstance\0")
        else {
            return res;
        };
        let Ok(vk_enum_devices) =
            lib.get::<vk_abi::PfnVkEnumeratePhysicalDevices>(b"vkEnumeratePhysicalDevices\0")
        else {
            return res;
        };
        let Ok(vk_queue_props) = lib.get::<vk_abi::PfnVkGetPhysicalDeviceQueueFamilyProperties>(
            b"vkGetPhysicalDeviceQueueFamilyProperties\0",
        ) else {
            return res;
        };
        let vk_enum_exts = lib
            .get::<vk_abi::PfnVkEnumerateDeviceExtensionProperties>(
                b"vkEnumerateDeviceExtensionProperties\0",
            )
            .ok();

        let app_name = c"Atom";
        let app_info = vk_abi::VkApplicationInfo {
            s_type: vk_abi::VK_STRUCTURE_TYPE_APPLICATION_INFO,
            p_next: std::ptr::null(),
            p_application_name: app_name.as_ptr(),
            application_version: 1,
            p_engine_name: app_name.as_ptr(),
            engine_version: 1,
            api_version: vk_abi::VK_API_VERSION_1_3,
        };
        let create_info = vk_abi::VkInstanceCreateInfo {
            s_type: vk_abi::VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO,
            p_next: std::ptr::null(),
            flags: 0,
            p_application_info: &app_info,
            enabled_layer_count: 0,
            pp_enabled_layer_names: std::ptr::null(),
            enabled_extension_count: 0,
            pp_enabled_extension_names: std::ptr::null(),
        };

        let mut instance: vk_abi::VkInstance = std::ptr::null_mut();
        if vk_create_instance(&create_info, std::ptr::null(), &mut instance) != vk_abi::VK_SUCCESS
            || instance.is_null()
        {
            return res;
        }

        let mut dev_count: u32 = 0;
        if vk_enum_devices(instance, &mut dev_count, std::ptr::null_mut()) == vk_abi::VK_SUCCESS
            && dev_count > 0
        {
            let mut devs: Vec<vk_abi::VkPhysicalDevice> =
                vec![std::ptr::null_mut(); dev_count.min(16) as usize];
            let mut fetched = devs.len() as u32;
            if vk_enum_devices(instance, &mut fetched, devs.as_mut_ptr()) == vk_abi::VK_SUCCESS {
                for dev in devs.into_iter().take(fetched as usize) {
                    if dev.is_null() {
                        continue;
                    }
                    let mut q_count: u32 = 0;
                    vk_queue_props(dev, &mut q_count, std::ptr::null_mut());
                    if q_count == 0 {
                        continue;
                    }
                    let mut props = vec![
                        vk_abi::VkQueueFamilyProperties::default();
                        q_count.min(64) as usize
                    ];
                    let mut q_fetched = props.len() as u32;
                    vk_queue_props(dev, &mut q_fetched, props.as_mut_ptr());
                    for q in props.into_iter().take(q_fetched as usize) {
                        if q.queue_count == 0 {
                            continue;
                        }
                        if (q.queue_flags & vk_abi::VK_QUEUE_VIDEO_DECODE_BIT_KHR) != 0 {
                            res.vulkan_video_decode_queue = true;
                        }
                        if (q.queue_flags & vk_abi::VK_QUEUE_VIDEO_ENCODE_BIT_KHR) != 0 {
                            res.vulkan_video_encode_queue = true;
                        }
                    }

                    if let Some(ref enum_exts) = vk_enum_exts {
                        let mut ext_count: u32 = 0;
                        if enum_exts(dev, std::ptr::null(), &mut ext_count, std::ptr::null_mut())
                            == vk_abi::VK_SUCCESS
                            && ext_count > 0
                        {
                            let mut exts = vec![
                                vk_abi::VkExtensionProperties::default();
                                ext_count.min(1024) as usize
                            ];
                            let mut fetched_exts = exts.len() as u32;
                            if enum_exts(dev, std::ptr::null(), &mut fetched_exts, exts.as_mut_ptr())
                                == vk_abi::VK_SUCCESS
                            {
                                for ext in exts.into_iter().take(fetched_exts as usize) {
                                    let name = std::ffi::CStr::from_ptr(ext.extension_name.as_ptr());
                                    match name.to_bytes() {
                                        b"VK_KHR_video_encode_h264" => res.h264_hw_enc = true,
                                        b"VK_KHR_video_decode_h264" => res.h264_hw_dec = true,
                                        b"VK_KHR_video_encode_av1" => res.av1_hw_enc = true,
                                        b"VK_KHR_video_decode_av1" => res.av1_hw_dec = true,
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        vk_destroy_instance(instance, std::ptr::null());
    }

    res
}

/// Runtime Vulkan Video session readiness handle (zero build-time SDK dependency).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VulkanVideoSession {
    probe: HwProbeResult,
}

impl VulkanVideoSession {
    pub fn try_open() -> Self {
        Self {
            probe: probe_hw_video(),
        }
    }

    pub fn probe(&self) -> HwProbeResult {
        self.probe
    }

    pub fn is_decode_ready(&self) -> bool {
        self.probe.vulkan_video_decode_queue || self.probe.videotoolbox_present
    }

    pub fn is_encode_ready(&self) -> bool {
        self.probe.vulkan_video_encode_queue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hw_video_probe_does_not_panic() {
        let session = VulkanVideoSession::try_open();
        let res = session.probe();
        #[cfg(not(target_os = "macos"))]
        assert!(!res.videotoolbox_present);
        #[cfg(target_os = "macos")]
        assert!(!res.vulkan_loader_present);
        if res.vulkan_video_decode_queue || res.vulkan_video_encode_queue {
            assert!(res.vulkan_loader_present);
        }
        assert_eq!(session.is_encode_ready(), res.vulkan_video_encode_queue);
    }
}
