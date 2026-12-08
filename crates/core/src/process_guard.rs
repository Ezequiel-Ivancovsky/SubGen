//! Process-wide child PID registry so closing or terminating SubsGen always
//! stops every inference worker (`subsgen-worker`, `nemo-speech`, `ffmpeg`)
//! and releases all loaded model memory (RAM, Metal VRAM, CoreML ANE).

use std::sync::atomic::{AtomicI32, Ordering};

const MAX_TRACKED_CHILDREN: usize = 64;

#[allow(clippy::declare_interior_mutable_const)]
const ZERO_PID: AtomicI32 = AtomicI32::new(0);
static ACTIVE_PIDS: [AtomicI32; MAX_TRACKED_CHILDREN] = [ZERO_PID; MAX_TRACKED_CHILDREN];

/// RAII registration of a spawned child process PID.
/// Automatically unregisters when the child has finished and been reaped.
pub struct ChildPidGuard {
    slot: Option<usize>,
    pid: i32,
}

impl ChildPidGuard {
    pub fn register(pid: Option<u32>) -> Self {
        let Some(raw) = pid.filter(|&p| p > 0 && p <= i32::MAX as u32) else {
            return Self { slot: None, pid: 0 };
        };
        let pid = raw as i32;
        for (idx, slot) in ACTIVE_PIDS.iter().enumerate() {
            if slot
                .compare_exchange(0, pid, Ordering::AcqRel, Ordering::Relaxed)
                .is_ok()
            {
                return Self {
                    slot: Some(idx),
                    pid,
                };
            }
        }
        Self { slot: None, pid }
    }
}

impl Drop for ChildPidGuard {
    fn drop(&mut self) {
        if let Some(idx) = self.slot.take() {
            let _ =
                ACTIVE_PIDS[idx].compare_exchange(self.pid, 0, Ordering::AcqRel, Ordering::Relaxed);
        }
    }
}

#[cfg(unix)]
unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    fn signal(sig: i32, handler: usize) -> usize;
    fn raise(sig: i32) -> i32;
}

#[cfg(unix)]
const SIGINT: i32 = 2;
#[cfg(unix)]
const SIGKILL: i32 = 9;
#[cfg(unix)]
const SIGTERM: i32 = 15;
#[cfg(unix)]
const WNOHANG: i32 = 1;
#[cfg(unix)]
const SIG_DFL: usize = 0;

/// Immediately terminates every tracked child process so no model stays loaded
/// in memory after the app closes or receives a termination signal.
///
/// Async-signal-safe on Unix (uses only atomics and POSIX `kill`/`waitpid`).
pub fn terminate_all_children() {
    for slot in &ACTIVE_PIDS {
        let pid = slot.swap(0, Ordering::AcqRel);
        if pid > 0 {
            terminate_pid(pid);
        }
    }
}

#[cfg(unix)]
fn terminate_pid(pid: i32) {
    unsafe {
        let _ = kill(pid, SIGKILL);
        let _ = waitpid(pid, std::ptr::null_mut(), WNOHANG);
    }
}

#[cfg(not(unix))]
fn terminate_pid(pid: i32) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
    }
}

#[cfg(unix)]
extern "C" fn handle_termination_signal(sig: i32) {
    terminate_all_children();
    unsafe {
        signal(sig, SIG_DFL);
        raise(sig);
    }
}

/// Installs async-signal-safe `SIGINT` and `SIGTERM` handlers that terminate
/// all active inference child processes before re-raising the default signal.
pub fn install_signal_handlers() {
    #[cfg(unix)]
    unsafe {
        let handler = handle_termination_signal as *const () as usize;
        signal(SIGINT, handler);
        signal(SIGTERM, handler);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_registers_and_terminate_kills_child() {
        #[cfg(unix)]
        {
            let mut child = std::process::Command::new("sleep")
                .arg("30")
                .spawn()
                .expect("spawn sleep");
            let guard = ChildPidGuard::register(Some(child.id()));
            assert!(guard.slot.is_some());
            terminate_all_children();
            let status = child.wait().expect("wait killed child");
            assert!(!status.success());
            drop(guard);
        }
    }
}
