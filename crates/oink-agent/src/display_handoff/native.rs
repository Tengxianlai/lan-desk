use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{Config, Failure};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "platform", rename_all = "snake_case")]
pub(super) enum Hardware {
    Windows { permanent: String, shared: String },
    Mac { uuid: String },
}

#[cfg(any(windows, target_os = "macos"))]
fn output(command: &mut std::process::Command, timeout: std::time::Duration) -> std::io::Result<String> {
    use std::{io::Read, process::Stdio, thread, time::Instant};
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let stdout = child.stdout.take().expect("piped stdout");
    let reader = thread::spawn(move || {
        let mut data = Vec::new();
        stdout.take(8192).read_to_end(&mut data)?;
        String::from_utf8(data).map_err(std::io::Error::other)
    });
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                return Err(std::io::Error::other("display helper failed"));
            }
            return reader
                .join()
                .map_err(|_| std::io::Error::other("display helper output failed"))?;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "display helper timed out",
            ));
        }
        thread::sleep(std::time::Duration::from_millis(25));
    }
}

#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod windows;

pub(super) fn configure(dir: &Path, windows: u8, mac: u8, uuid: Option<&str>) -> Result<Hardware, &'static str> {
    #[cfg(windows)]
    {
        let _ = uuid;
        windows::configure(dir, windows, mac)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (dir, windows);
        mac::configure(mac, uuid)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (dir, windows, mac, uuid);
        Err("Display handoff requires Windows or macOS.")
    }
}

pub(super) fn give_to_mac(
    dir: &Path,
    config: &Config,
    confirm: impl FnOnce() -> Result<(), Failure>,
) -> Result<(), Failure> {
    #[cfg(windows)]
    return windows::give_to_mac(dir, config, confirm);
    #[cfg(not(windows))]
    {
        let _ = (dir, config, confirm);
        Err(Failure::Unsupported)
    }
}

pub(super) fn restore_windows(dir: &Path, config: &Config) -> Result<bool, Failure> {
    #[cfg(windows)]
    return windows::restore(dir, config);
    #[cfg(not(windows))]
    {
        let _ = (dir, config);
        Err(Failure::Unsupported)
    }
}

pub(super) fn verify_windows(dir: &Path, config: &Config) -> Result<(), Failure> {
    #[cfg(windows)]
    return windows::verify(dir, config);
    #[cfg(not(windows))]
    {
        let _ = (dir, config);
        Err(Failure::Unsupported)
    }
}

pub(super) fn restore_mac_layout(dir: &Path, config: &Config) -> Result<(), Failure> {
    #[cfg(windows)]
    return windows::restore_mac_layout(dir, config);
    #[cfg(not(windows))]
    {
        let _ = (dir, config);
        Err(Failure::Unsupported)
    }
}

pub(super) fn wake_mac(config: &Config) -> Result<(), Failure> {
    #[cfg(target_os = "macos")]
    return mac::wake(config);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = config;
        Err(Failure::Unsupported)
    }
}

pub(super) fn confirm_mac(config: &Config) -> Result<(), Failure> {
    #[cfg(target_os = "macos")]
    return mac::confirm(config);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = config;
        Err(Failure::Unsupported)
    }
}

pub(super) fn select_windows(config: &Config) -> Result<(), Failure> {
    #[cfg(target_os = "macos")]
    return mac::select_windows(config);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = config;
        Err(Failure::Unsupported)
    }
}
