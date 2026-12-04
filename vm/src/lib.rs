//! The protected VM payload. Microdroid loads it as `libpayload.so` and calls
//! `AVmPayload_main`. It attests the VM, receives the encrypted model, and
//! answers prompts with llama.cpp. The host talks to it over vsock.

// The entry point is left out of test builds, which leaves most code unused there.
#![cfg_attr(test, allow(dead_code))]

#[macro_use]
mod log;
mod avf;
mod delivery;
mod engine;
mod llama;
mod messages;
mod server;
mod storage;

/// Entry point called by Microdroid (`vm_main.h`). Never returns while the VM runs.
#[cfg(not(test))]
#[no_mangle]
pub extern "C" fn AVmPayload_main() -> std::ffi::c_int {
    std::panic::catch_unwind(server::run).unwrap_or_else(|_| {
        error!("Payload panicked");
        1
    })
}
