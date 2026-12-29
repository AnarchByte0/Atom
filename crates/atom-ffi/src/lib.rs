#[cfg(feature = "client")]
pub mod audio;
#[cfg(feature = "client")]
pub mod client;
#[cfg(feature = "compat")]
pub mod compat;
#[cfg(feature = "sfu")]
pub mod sfu;
pub mod status;
#[cfg(feature = "video")]
pub mod video;

use atom_protocol::PROTOCOL_VERSION;
pub use status::{ATOM_ABI_VERSION, AtomStatus};

#[unsafe(no_mangle)]
pub extern "C" fn atom_protocol_version() -> u32 {
    PROTOCOL_VERSION as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn atom_abi_version() -> u32 {
    ATOM_ABI_VERSION
}
