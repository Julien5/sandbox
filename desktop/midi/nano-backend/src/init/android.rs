pub fn init_android_context(vm: *mut std::ffi::c_void) {
    unsafe {
        ndk_context::initialize_android_context(vm, std::ptr::null_mut());
    }
}

/*
example use:
pub extern "system" fn JNI_OnLoad(
    vm: *mut std::ffi::c_void,
    _reserved: *mut std::ffi::c_void,
) -> i32 {
    log::info!("nano: JNI_OnLoad called, initializing ndk_context");
    unsafe {
        ndk_context::initialize_android_context(vm, std::ptr::null_mut());
    }
    0x00010006 // JNI_VERSION_1_6
}
*/

pub fn ensure_android_context() {
    if std::panic::catch_unwind(ndk_context::android_context).is_ok() {
        log::info!("nano: ndk_context already initialized (by JNI_OnLoad)");
    } else {
        log::warn!("nano: ndk_context still not initialized after JNI_OnLoad");
    }
}
