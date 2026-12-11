//! Plain host time shims extracted from `vm/ffi/stdlib/sys_env.rs` (PLAN-1314).
use std::time::{SystemTime, UNIX_EPOCH};

/// Get current time in milliseconds since Unix epoch.
pub fn shim_time_now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// Get current time in seconds since Unix epoch.
pub fn shim_time_now_sec() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

/// Sleep for specified milliseconds.
pub fn shim_time_sleep_ms(ms: i32) {
    std::thread::sleep(std::time::Duration::from_millis(ms as u64));
}

/// Get current timestamp as a string (seconds since epoch).
pub fn shim_time_now() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string()
}

/// Return the local civil clock and Unix time for one Windows clock sample.
#[cfg(windows)]
pub fn local_clock_json() -> String {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::SystemInformation::GetSystemTime;
    use windows_sys::Win32::System::Time::{SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime};

    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    let mut utc_ticks = FILETIME::default();
    let mut local_ticks = FILETIME::default();
    // Each API receives a valid pointer and writes only to the indicated output.
    unsafe {
        GetSystemTime(&mut utc);
        if SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0
            || SystemTimeToFileTime(&utc, &mut utc_ticks) == 0
            || SystemTimeToFileTime(&local, &mut local_ticks) == 0
        {
            return String::new();
        }
    }

    let ticks = |time: FILETIME| (i64::from(time.dwHighDateTime) << 32) | i64::from(time.dwLowDateTime);
    let epoch_ms = ticks(utc_ticks) / 10_000 - 11_644_473_600_000;
    let offset = (ticks(local_ticks) - ticks(utc_ticks)) / 600_000_000;
    serde_json::json!({
        "date": format!("{:04}-{:02}-{:02}", local.wYear, local.wMonth, local.wDay),
        "time": format!("{:02}:{:02}", local.wHour, local.wMinute),
        "epoch": epoch_ms.to_string(),
        "off": offset,
    })
    .to_string()
}

#[cfg(not(windows))]
pub fn local_clock_json() -> String {
    String::new()
}
