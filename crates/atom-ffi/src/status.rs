use std::panic::{AssertUnwindSafe, catch_unwind};

pub const ATOM_ABI_VERSION: u32 = 1;

/// Unified C-ABI status codes returned by `atom_ffi` functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum AtomStatus {
    Ok = 0,
    NullPtr = -1,
    InvalidArg = -2,
    BufferTooSmall = -3,
    NetworkError = -4,
    InternalPanic = -99,
}

/// Runs an FFI body inside `catch_unwind` so a Rust panic never crosses into the JVM.
#[inline]
pub fn ffi_guard<F>(f: F) -> i32
where
    F: FnOnce() -> i32,
{
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(AtomStatus::InternalPanic as i32)
}

#[inline]
pub fn ffi_guard_ptr<T, F>(f: F) -> *mut T
where
    F: FnOnce() -> *mut T,
{
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(std::ptr::null_mut())
}

#[inline]
pub fn ffi_guard_void<F>(f: F)
where
    F: FnOnce(),
{
    let _ = catch_unwind(AssertUnwindSafe(f));
}
