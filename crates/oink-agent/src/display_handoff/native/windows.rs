use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};

use super::{Config, Failure, Hardware, output};

const BRIDGE: &str = r#"
$ErrorActionPreference='Stop'
try {
    Add-Type -TypeDefinition $env:LANDESK_DISPLAY_CSHARP
    if ($env:LANDESK_DISPLAY_OP -eq 'discover') {
        $paths = [WindowsDisplay]::Discover()
        [WindowsDisplay]::Configure($paths[0],$paths[1],[uint32]$env:LANDESK_WINDOWS,[uint32]$env:LANDESK_MAC)
        if ([WindowsDisplay]::Input() -ne [uint32]$env:LANDESK_WINDOWS) { exit 4 }
        [WindowsDisplay]::CaptureDual($env:LANDESK_SNAPSHOT)
        $paths | ConvertTo-Json -Compress
        exit 0
    }
    [WindowsDisplay]::Configure($env:LANDESK_PERMANENT,$env:LANDESK_SHARED,[uint32]$env:LANDESK_WINDOWS,[uint32]$env:LANDESK_MAC)
    switch ($env:LANDESK_DISPLAY_OP) {
        'give' {
            [WindowsDisplay]::SelectMac($env:LANDESK_SNAPSHOT, [Func[bool]]{
                [Console]::WriteLine('check-mac')
                [Console]::Out.Flush()
                [Console]::ReadLine() -ceq 'commit'
            })
        }
        'restore' {
            [WindowsDisplay]::Restore($env:LANDESK_SNAPSHOT)
            [WindowsDisplay]::Input()
        }
        'verify' {
            if (![WindowsDisplay]::WaitForWindowsInput()) { exit 8 }
        }
        'rollback-return' { [WindowsDisplay]::KeepMacLayout() }
        default { exit 9 }
    }
    exit 0
} catch {
    if ($_.Exception.ToString().Contains('Could not verify rollback')) { exit 8 }
    exit 6
}
"#;

fn helper(operation: &str, windows: u8, mac: u8) -> Option<Command> {
    let system = PathBuf::from(std::env::var_os("SystemRoot")?);
    let mut command = Command::new(system.join("System32/WindowsPowerShell/v1.0/powershell.exe"));
    let code: Vec<u8> = BRIDGE.encode_utf16().flat_map(u16::to_le_bytes).collect();
    command
        .creation_flags(0x0800_0000)
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-EncodedCommand"])
        .arg(STANDARD.encode(code))
        .env("LANDESK_DISPLAY_CSHARP", include_str!("../WindowsDisplay.cs"))
        .env("LANDESK_DISPLAY_OP", operation)
        .env("LANDESK_WINDOWS", windows.to_string())
        .env("LANDESK_MAC", mac.to_string());
    Some(command)
}

pub(super) fn configure(dir: &Path, windows: u8, mac: u8) -> Result<Hardware, &'static str> {
    let mut command = helper("discover", windows, mac).ok_or("Windows PowerShell is unavailable.")?;
    command.env("LANDESK_SNAPSHOT", dir.join("display-handoff-dual.layout"));
    let value = output(&mut command, Duration::from_secs(6)).map_err(
        |_| "Extend the two Windows screens, make the shared right screen primary, and verify the Windows DDC input.",
    )?;
    let [permanent, shared] =
        serde_json::from_str(value.trim()).map_err(|_| "Windows did not identify both display paths.")?;
    Ok(Hardware::Windows { permanent, shared })
}

fn configured(operation: &str, dir: &Path, config: &Config) -> Result<Command, Failure> {
    let Hardware::Windows { permanent, shared } = &config.hardware else {
        return Err(Failure::Unconfigured);
    };
    let mut command = helper(operation, config.windows_input, config.mac_input).ok_or(Failure::MonitorUnavailable)?;
    command
        .env("LANDESK_PERMANENT", permanent)
        .env("LANDESK_SHARED", shared)
        .env("LANDESK_SNAPSHOT", dir.join("display-handoff-dual.layout"));
    Ok(command)
}

pub(super) fn give_to_mac(
    dir: &Path,
    config: &Config,
    confirm: impl FnOnce() -> Result<(), Failure>,
) -> Result<(), Failure> {
    let mut child = configured("give", dir, config)?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Failure::MonitorUnavailable)?;
    let mut stdin = child.stdin.take().expect("piped input");
    let stdout = child.stdout.take().expect("piped output");
    let (sender, ready) = mpsc::sync_channel(1);
    let reader = thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line == "check-mac" {
                let _ = sender.try_send(());
            }
        }
    });
    let result = if ready.recv_timeout(Duration::from_secs(7)).is_ok() {
        let result = confirm();
        if result.is_ok() && stdin.write_all(b"commit\r\n").is_err() {
            Err(Failure::LayoutFailed)
        } else {
            result
        }
    } else {
        Err(Failure::LayoutFailed)
    };
    // EOF is also an abort: the helper owns the original DDC handle until rollback.
    drop(stdin);
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            let _ = reader.join();
            return match status.code() {
                Some(0) => result,
                Some(8) => Err(Failure::RestoreUnverified),
                _ => result.and(Err(Failure::LayoutFailed)),
            };
        }
        if Instant::now() >= deadline {
            // The helper has bounded rollback and may still own a driver call.
            // Allow it to finish independently after EOF.
            thread::spawn(move || {
                let _ = child.wait();
                let _ = reader.join();
            });
            return Err(Failure::RestoreUnverified);
        }
        thread::sleep(Duration::from_millis(35));
    }
}

pub(super) fn restore(dir: &Path, config: &Config) -> Result<bool, Failure> {
    let current =
        output(&mut configured("restore", dir, config)?, Duration::from_secs(7)).map_err(|_| Failure::LayoutFailed)?;
    let current = current.trim().parse::<i32>().map_err(|_| Failure::LayoutFailed)?;
    Ok(current == i32::from(config.windows_input))
}

pub(super) fn verify(dir: &Path, config: &Config) -> Result<(), Failure> {
    output(&mut configured("verify", dir, config)?, Duration::from_secs(8))
        .map(|_| ())
        .map_err(|_| Failure::RestoreUnverified)
}

pub(super) fn restore_mac_layout(dir: &Path, config: &Config) -> Result<(), Failure> {
    output(&mut configured("rollback-return", dir, config)?, Duration::from_secs(6))
        .map(|_| ())
        .map_err(|_| Failure::RestoreUnverified)
}
