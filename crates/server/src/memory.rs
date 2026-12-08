//! The server's peak resident memory, logged for sizing its container (#6004, read by #6006).
//!
//! NOT IN SPEC: operational, like `loops.rs`. The peak is the kernel's high-water mark of the process's
//! resident set (`VmHWM` in `/proc/self/status`), so a peak between two looks is never missed. The loop
//! logs it as `server.memory.peak` once `MEMORY_PEAK_FIRST_LOG_SECONDS` after boot, then at each new peak,
//! looking every `MEMORY_PEAK_POLL_SECONDS`; the drain logs it once more as the server stops, since the
//! container sleeps after five idle minutes, before the first look. Off Linux there is no such file and
//! nothing is logged.

use std::time::Duration;

use crate::config::{MEMORY_PEAK_FIRST_LOG_SECONDS, MEMORY_PEAK_POLL_SECONDS};

/// `VmHWM`'s value in a `/proc/<pid>/status` text, in KiB; none without the line.
pub fn peak_kib_of(status: &str) -> Option<u64> {
    status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .and_then(|rest| rest.trim().strip_suffix("kB"))
        .and_then(|kib| kib.trim().parse().ok())
}

/// This process's peak resident memory in KiB; none off Linux.
pub fn peak_kib() -> Option<u64> {
    peak_kib_of(&std::fs::read_to_string("/proc/self/status").ok()?)
}

/// Logs the peak as one line, `at` saying why: `boot` (the first look), `peak` (a new one) or `stop`.
pub fn log_peak(at: &'static str, kib: u64) {
    tracing::info!(event = "server.memory.peak", at = at, "peakKib" = kib);
}

fn seconds(value: i64) -> Duration {
    Duration::from_secs(u64::try_from(value).unwrap_or(0))
}

/// The loop: the first look `MEMORY_PEAK_FIRST_LOG_SECONDS` after boot, logged; then every
/// `MEMORY_PEAK_POLL_SECONDS`, logged when past the last one logged.
pub async fn run_peak_log(_: ()) {
    tokio::time::sleep(seconds(MEMORY_PEAK_FIRST_LOG_SECONDS)).await;
    let mut logged: Option<u64> = None;
    loop {
        if let Some(kib) = peak_kib()
            && logged.is_none_or(|was| kib > was)
        {
            log_peak(if logged.is_none() { "boot" } else { "peak" }, kib);
            logged = Some(kib);
        }
        tokio::time::sleep(seconds(MEMORY_PEAK_POLL_SECONDS)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_peak_is_vm_hwm_in_kib() {
        let status =
            "Name:\tjackioh-server\nVmPeak:\t  912340 kB\nVmHWM:\t  204812 kB\nVmRSS:\t  198000 kB\n";
        assert_eq!(peak_kib_of(status), Some(204_812));
        assert_eq!(peak_kib_of("Name:\tjackioh-server\nVmRSS:\t 1 kB\n"), None);
        assert_eq!(peak_kib_of("VmHWM:\t  many kB\n"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_process_has_a_peak_on_linux() {
        assert!(peak_kib().is_some_and(|kib| kib > 0));
    }
}
