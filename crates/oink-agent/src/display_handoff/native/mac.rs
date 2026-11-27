use std::{
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use super::{Config, Failure, Hardware, output};

fn ddc() -> Option<PathBuf> {
    let mut candidates = vec![
        PathBuf::from("/opt/homebrew/bin/m1ddc"),
        PathBuf::from("/usr/local/bin/m1ddc"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(PathBuf::from(home).join("Library/Application Support/DisplaySwitch/m1ddc"));
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn parse_uuid(uuid: &str) -> Option<&str> {
    if uuid.len() != 36 {
        return None;
    }
    uuid.bytes()
        .enumerate()
        .all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
        .then_some(uuid)
}

fn autodetect() -> Option<String> {
    let list = output(
        Command::new(ddc()?).args(["display", "list", "detailed"]),
        Duration::from_secs(2),
    )
    .ok()?;
    single_display_uuid(&list).map(str::to_owned)
}

fn single_display_uuid(list: &str) -> Option<&str> {
    let mut ids = list.lines().filter_map(|line| {
        let (field, value) = line.split_once(':')?;
        field
            .trim()
            .trim_start_matches('-')
            .trim_start()
            .eq_ignore_ascii_case("System UUID")
            .then_some(value.trim())
            .and_then(parse_uuid)
    });
    let id = ids.next()?;
    ids.next().is_none().then_some(id)
}

fn read(uuid: &str) -> Option<u8> {
    let text = output(
        Command::new(ddc()?).args(["--read-wait", "90", "display", uuid, "get", "input"]),
        Duration::from_millis(1200),
    )
    .ok()?;
    text.trim().parse().ok()
}

pub(super) fn configure(mac: u8, uuid: Option<&str>) -> Result<Hardware, &'static str> {
    if ddc().is_none() {
        return Err("Install m1ddc on the Mac (brew install m1ddc).");
    }
    let uuid = match uuid.filter(|uuid| !uuid.trim().is_empty()) {
        Some(uuid) => parse_uuid(uuid.trim()).map(str::to_owned),
        None => autodetect(),
    }
    .ok_or("Enter the shared monitor's System UUID from m1ddc display list detailed.")?;
    if read(&uuid) != Some(mac) {
        return Err("Show the Mac on the shared screen and check the configured Mac DDC input.");
    }
    Ok(Hardware::Mac { uuid })
}

fn uuid(config: &Config) -> Result<&str, Failure> {
    let Hardware::Mac { uuid } = &config.hardware else {
        return Err(Failure::Unconfigured);
    };
    parse_uuid(uuid).ok_or(Failure::Unconfigured)
}

pub(super) fn wake(config: &Config) -> Result<(), Failure> {
    uuid(config)?;
    ddc().ok_or(Failure::MonitorUnavailable)?;
    let mut child = Command::new("/usr/bin/caffeinate")
        .args(["-u", "-t", "25"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Failure::MonitorUnavailable)?;
    thread::sleep(Duration::from_millis(250));
    if child.try_wait().map_err(|_| Failure::MonitorUnavailable)?.is_some() {
        return Err(Failure::MonitorUnavailable);
    }
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub(super) fn confirm(config: &Config) -> Result<(), Failure> {
    let uuid = uuid(config)?;
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if read(uuid) == Some(config.mac_input) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(200));
    }
    Err(Failure::TimedOut)
}

pub(super) fn select_windows(config: &Config) -> Result<(), Failure> {
    let uuid = uuid(config)?;
    // Refuse to set a different monitor or take over from a third input.
    if read(uuid) != Some(config.mac_input) {
        return Err(Failure::MonitorUnavailable);
    }
    output(
        Command::new(ddc().ok_or(Failure::MonitorUnavailable)?).args([
            "display",
            uuid,
            "set",
            "input",
            &config.windows_input.to_string(),
        ]),
        Duration::from_secs(2),
    )
    .map(|_| ())
    .map_err(|_| Failure::MonitorUnavailable)
}

#[cfg(test)]
mod tests {
    use super::single_display_uuid;

    #[test]
    fn display_handoff_reads_one_system_uuid_from_m1ddc() {
        let output = "[1] Shared monitor\n - System UUID:   AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE\n \
                      - EDID UUID:     11111111-2222-3333-4444-555555555555\n";
        assert_eq!(single_display_uuid(output), Some("AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE"));

        let two_displays = format!(
            "{output}[2] Other monitor\n - System UUID:   12345678-1234-1234-1234-123456789ABC\n"
        );
        assert_eq!(single_display_uuid(&two_displays), None);
    }
}
