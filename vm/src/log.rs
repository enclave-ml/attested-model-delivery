//! Logging to logcat inside the VM, or to stderr in host tests.

use std::ffi::{c_char, c_int, CString};

pub const INFO: c_int = 4;
pub const WARN: c_int = 5;
pub const ERROR: c_int = 6;

#[cfg(target_os = "android")]
extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

/// Writes a C string to the log.
///
/// # Safety
/// `text` must point to a valid NUL-terminated string.
pub unsafe fn write(priority: c_int, text: *const c_char) {
    #[cfg(target_os = "android")]
    __android_log_write(priority, c"pvm-payload".as_ptr(), text);
    #[cfg(not(target_os = "android"))]
    eprintln!(
        "[{priority}] {}",
        std::ffi::CStr::from_ptr(text).to_string_lossy()
    );
}

pub fn message(priority: c_int, text: String) {
    if let Ok(text) = CString::new(text) {
        unsafe { write(priority, text.as_ptr()) };
    }
}

macro_rules! info {
    ($($arg:tt)*) => { $crate::log::message($crate::log::INFO, format!($($arg)*)) };
}

macro_rules! warn {
    ($($arg:tt)*) => { $crate::log::message($crate::log::WARN, format!($($arg)*)) };
}

macro_rules! error {
    ($($arg:tt)*) => { $crate::log::message($crate::log::ERROR, format!($($arg)*)) };
}
