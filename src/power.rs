//! Keeps the computer from going to sleep while a job is running.
pub struct StayAwake(#[allow(dead_code)] Option<std::process::Child>);

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}

impl StayAwake {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        #[cfg(windows)]
        // SAFETY: plain Win32 call without pointers. ES_CONTINUOUS | ES_SYSTEM_REQUIRED
        unsafe {
            SetThreadExecutionState(0x8000_0001);
        }
        #[cfg(target_os = "macos")]
        let child = std::process::Command::new("/usr/bin/caffeinate").args(["-i", "-w", &std::process::id().to_string()]).spawn().ok();
        #[cfg(all(unix, not(target_os = "macos")))]
        let child = std::process::Command::new("systemd-inhibit")
            .args(["--what=idle:sleep", "--who=Kerfly", "--why=Laser job running", "sleep", "infinity"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok();
        #[cfg(windows)]
        let child = None;
        StayAwake(child)
    }
}

impl Drop for StayAwake {
    fn drop(&mut self) {
        #[cfg(windows)]
        // SAFETY: plain Win32 call without pointers. ES_CONTINUOUS
        unsafe {
            SetThreadExecutionState(0x8000_0000);
        }
        if let Some(c) = &mut self.0 {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
