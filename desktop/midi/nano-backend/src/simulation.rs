pub fn setting() -> Option<String> {
    let val = std::env::var("SIMULATION").ok().or_else(|| {
        #[cfg(target_os = "android")]
        {
            use crate::init::android;
            android::system_property("debug.nano.sim")
        }
        #[cfg(not(target_os = "android"))]
        {
            None
        }
    })?;
    if val.is_empty() {
        return None;
    }
    if val == "infinity" || val.parse::<u32>().is_ok() {
        Some(val)
    } else {
        None
    }
}

pub fn enabled() -> bool {
    setting().is_some()
}

pub fn infinite() -> bool {
    matches!(setting().as_deref(), Some("infinity"))
}

pub fn loop_count() -> u32 {
    setting().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0)
}
