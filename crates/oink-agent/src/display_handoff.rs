use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

use oink_foundation::DeviceId;
use oink_network::link::{LinkPath, LinkState};
use oink_protocol::v1::{
    Message, dto,
    schema::{WireDto, WireValue},
};
use serde::{Deserialize, Serialize};

use crate::{
    api::{ApiError, ApiResult, DeviceKey},
    node::{Node, lock},
};

mod native;

pub(crate) const CAPABILITY: &str = "landesk.display-handoff/1";
const HISTORY: usize = 32;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Status,
    Configure {
        peer: DeviceKey,
        windows_input: u8,
        mac_input: u8,
        mac_display: Option<String>,
    },
    Disable,
    Switch,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    ToMac,
    ToWindows,
}

fn direction() -> Option<Direction> {
    if cfg!(windows) {
        Some(Direction::ToMac)
    } else if cfg!(target_os = "macos") {
        Some(Direction::ToWindows)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", content = "detail", rename_all = "snake_case")]
pub enum Operation {
    Idle,
    Switching,
    Confirmed(Direction),
    Failed(Failure),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[repr(u8)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    Unconfigured = 1,
    NoDirectLink,
    Busy,
    InputsMismatch,
    MonitorUnavailable,
    LayoutFailed,
    TimedOut,
    RestoreUnverified,
    Unsupported,
}

impl Failure {
    fn from_code(code: u8) -> Result<(), Self> {
        Err(match code {
            0 => return Ok(()),
            1 => Self::Unconfigured,
            2 => Self::NoDirectLink,
            3 => Self::Busy,
            4 => Self::InputsMismatch,
            5 => Self::MonitorUnavailable,
            6 => Self::LayoutFailed,
            7 => Self::TimedOut,
            8 => Self::RestoreUnverified,
            _ => Self::Unsupported,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Status {
    direction: Option<Direction>,
    peer: Option<DeviceKey>,
    connected: bool,
    operation: Operation,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Config {
    peer: DeviceKey,
    windows_input: u8,
    mac_input: u8,
    hardware: native::Hardware,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mac_display: Option<String>,
}

fn settings(dir: &Path) -> PathBuf {
    dir.join("display-handoff.json")
}

fn read_config(dir: &Path) -> Option<Config> {
    let bytes = fs::read(settings(dir)).ok()?;
    let config: Config = serde_json::from_slice(&bytes).ok()?;
    if config.windows_input == 0 || config.mac_input == 0 || config.windows_input == config.mac_input {
        return None;
    }
    Some(config)
}

/// Windows still sees the paired Mac's display facts after putting the same
/// physical monitor back in its own desktop. Suppress just that screen in the
/// live projection, leaving saved placements and other Mac displays alone.
#[cfg(windows)]
pub(crate) struct Routing {
    peer: DeviceId,
    windows_display: String,
    mac_display: Option<String>,
}

#[cfg(windows)]
impl Routing {
    pub(crate) fn load(dir: &Path) -> Option<Self> {
        let config = read_config(dir)?;
        let native::Hardware::Windows { shared, .. } = config.hardware else {
            return None;
        };
        Some(Self {
            peer: config.peer.0,
            windows_display: shared,
            mac_display: config.mac_display,
        })
    }

    pub(crate) fn suppressed_screen(
        &self,
        local: &[oink_foundation::display::DisplayInfo],
        facts: &std::collections::BTreeMap<DeviceId, std::sync::Arc<dto::DeviceFacts>>,
    ) -> Option<oink_display::layout::ScreenId> {
        let shared = local
            .iter()
            .find(|d| d.key.eq_ignore_ascii_case(&self.windows_display))?;
        let remote = facts.get(&self.peer)?.displays().ok()?.0;
        let key = self.match_mac_display(shared, remote.iter().filter_map(crate::agent_api::display_fact))?;
        Some(oink_display::layout::ScreenId {
            device: self.peer,
            display: key,
        })
    }

    fn match_mac_display(
        &self,
        shared: &oink_foundation::display::DisplayInfo,
        remote: impl Iterator<Item = oink_foundation::display::DisplayInfo>,
    ) -> Option<String> {
        let mut matches = remote.filter(|display| {
            !display.is_builtin
                && !display.is_virtual
                && self.mac_display.as_ref().map_or_else(
                    || !shared.name.trim().is_empty() && display.name.trim().eq_ignore_ascii_case(shared.name.trim()),
                    |key| display.key.eq_ignore_ascii_case(key),
                )
        });
        let display = matches.next()?;
        matches.next().is_none().then_some(display.key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Step {
    WakeMac = 1,
    ConfirmMac,
    Return,
    SelectWindows,
}

impl Step {
    fn read(code: u8) -> Option<Self> {
        Some(match code {
            1 => Self::WakeMac,
            2 => Self::ConfirmMac,
            3 => Self::Return,
            4 => Self::SelectWindows,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Exchange {
    peer: DeviceId,
    id: u64,
    step: Step,
}

#[derive(Default)]
pub(crate) struct State {
    operation: Option<Operation>,
    local_return: Option<(DeviceId, u64)>,
    waiter: Option<(Exchange, mpsc::SyncSender<Result<(), Failure>>)>,
    inbound: Option<Exchange>,
    receipts: VecDeque<(Exchange, Result<(), Failure>)>,
}

fn invalid(message: impl Into<String>) -> ApiError {
    ApiError::InvalidArgument {
        message: message.into(),
    }
}

impl Node {
    pub(crate) fn display_handoff_command(&self, command: Command) -> ApiResult<Status> {
        let mut state = lock(&self.inner.display_handoff);
        let mut config = read_config(self.data_dir());
        match command {
            Command::Status => {}
            Command::Configure {
                peer,
                windows_input,
                mac_input,
                mac_display,
            } => {
                if state.operation == Some(Operation::Switching) || state.inbound.is_some() {
                    return Err(invalid("Display handoff is in progress."));
                }
                if peer.0 == self.id() || !self.link_config()?.applied().members.contains(&peer.0) {
                    return Err(invalid("Select the already paired device."));
                }
                if windows_input == 0 || mac_input == 0 || windows_input == mac_input {
                    return Err(invalid("Enter two different DDC input codes from 1 to 255."));
                }
                let hardware = native::configure(self.data_dir(), windows_input, mac_input, mac_display.as_deref())
                    .map_err(invalid)?;
                let next = Config {
                    peer,
                    windows_input,
                    mac_input,
                    hardware,
                    mac_display: if cfg!(windows) {
                        mac_display.map(|id| id.trim().to_owned()).filter(|id| !id.is_empty())
                    } else {
                        None
                    },
                };
                let bytes = serde_json::to_vec_pretty(&next).map_err(|e| invalid(e.to_string()))?;
                oink_foundation::storage::atomic_write(&settings(self.data_dir()), &bytes)
                    .map_err(|e| invalid(format!("Could not save display handoff settings: {e}")))?;
                config = Some(next);
                state.operation = None;
                state.receipts.clear();
                #[cfg(windows)]
                self.link_config()?.refresh_display_handoff_routing();
            }
            Command::Disable => {
                if state.operation == Some(Operation::Switching) || state.inbound.is_some() {
                    return Err(invalid("Display handoff is in progress."));
                }
                match fs::remove_file(settings(self.data_dir())) {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(invalid(format!("Could not disable display handoff: {error}"))),
                }
                config = None;
                state.operation = None;
                state.receipts.clear();
                #[cfg(windows)]
                self.link_config()?.refresh_display_handoff_routing();
            }
            Command::Switch => {
                if state.operation == Some(Operation::Switching) || state.inbound.is_some() {
                    return Err(invalid("Display handoff is in progress."));
                }
                let Some(saved) = config.clone() else {
                    return Err(invalid("Configure display handoff on both computers first."));
                };
                if !self.display_handoff_link(saved.peer.0) {
                    state.operation = Some(Operation::Failed(Failure::NoDirectLink));
                } else {
                    let mut nonce = [0; 8];
                    getrandom::fill(&mut nonce).map_err(|_| invalid("Could not create a display transaction."))?;
                    let id = u64::from_le_bytes(nonce).max(1);
                    let node = self.clone();
                    state.operation = Some(Operation::Switching);
                    if direction() == Some(Direction::ToWindows) {
                        state.local_return = Some((saved.peer.0, id));
                    }
                    self.inner.rt.spawn_blocking(move || {
                        let result = match direction() {
                            Some(Direction::ToMac) => node.switch_to_mac(&saved, id),
                            Some(Direction::ToWindows) => node.ask(&saved, id, Step::Return, Duration::from_secs(42)),
                            None => Err(Failure::Unsupported),
                        };
                        let mut state = lock(&node.inner.display_handoff);
                        state.local_return = None;
                        state.operation = Some(result.map_or_else(Operation::Failed, |()| {
                            Operation::Confirmed(direction().expect("a supported host completed the switch"))
                        }));
                    });
                }
            }
        }
        Ok(Status {
            direction: direction(),
            peer: config.as_ref().map(|config| config.peer),
            connected: config
                .as_ref()
                .is_some_and(|config| self.display_handoff_link(config.peer.0)),
            operation: if state.inbound.is_some_and(|exchange| exchange.step == Step::Return) {
                Operation::Switching
            } else {
                state.operation.unwrap_or(Operation::Idle)
            },
        })
    }

    fn display_handoff_link(&self, peer: DeviceId) -> bool {
        self.links().ok().is_some_and(|layer| {
            layer.links().by_peer(peer).is_some_and(|link| {
                link.state == LinkState::Ready && link.path == LinkPath::Direct && link.agreement.contains(CAPABILITY)
            })
        })
    }

    fn send_display_message(&self, peer: DeviceId, message: Message) -> Result<(), Failure> {
        self.link_config()
            .and_then(|config| config.send_device_control(peer, message))
            .map_err(|_| Failure::NoDirectLink)
    }

    fn ask(&self, config: &Config, id: u64, step: Step, timeout: Duration) -> Result<(), Failure> {
        let exchange = Exchange {
            peer: config.peer.0,
            id,
            step,
        };
        let (sender, receiver) = mpsc::sync_channel(1);
        {
            let mut state = lock(&self.inner.display_handoff);
            if state.waiter.is_some() {
                return Err(Failure::Busy);
            }
            state.waiter = Some((exchange, sender));
        }
        let request = dto::DisplayHandoffRequest::from_raw(
            [
                (1, id.write()),
                (2, (step as u8).write()),
                (3, config.windows_input.write()),
                (4, config.mac_input.write()),
            ]
            .into(),
        )
        .expect("typed display handoff request");
        let result = self
            .send_display_message(exchange.peer, Message::DisplayHandoffRequest(request))
            .and_then(|()| receiver.recv_timeout(timeout).unwrap_or(Err(Failure::TimedOut)));
        lock(&self.inner.display_handoff).waiter = None;
        result
    }

    fn reply(&self, exchange: Exchange, result: Result<(), Failure>) {
        let result = dto::DisplayHandoffResult::from_raw(
            [
                (1, exchange.id.write()),
                (2, (exchange.step as u8).write()),
                (3, result.err().map_or(0, |failure| failure as u8).write()),
            ]
            .into(),
        )
        .expect("typed display handoff result");
        let _ = self.send_display_message(exchange.peer, Message::DisplayHandoffResult(result));
    }

    pub(crate) fn receive_display_handoff(&self, peer: DeviceKey, message: Message) {
        if !self.display_handoff_link(peer.0) {
            return;
        }
        let mut state = lock(&self.inner.display_handoff);
        if let Message::DisplayHandoffResult(result) = message {
            let (Ok(id), Ok(step), Ok(code)) = (result.transaction(), result.step(), result.code()) else {
                return;
            };
            if let Some((exchange, sender)) = &state.waiter
                && exchange.peer == peer.0
                && exchange.id == id
                && exchange.step as u8 == step
            {
                let _ = sender.try_send(Failure::from_code(code));
            }
            return;
        }
        let Message::DisplayHandoffRequest(request) = message else {
            return;
        };
        let (Ok(id), Ok(code), Ok(windows_input), Ok(mac_input)) = (
            request.transaction(),
            request.step(),
            request.windows_input(),
            request.mac_input(),
        ) else {
            return;
        };
        let Some(step) = Step::read(code) else { return };
        if id == 0 {
            return;
        }
        let exchange = Exchange { peer: peer.0, id, step };
        let config = read_config(self.data_dir());
        let config = config.filter(|saved| saved.peer == peer);
        let error = match (&config, direction(), step) {
            (None, _, _) => Some(Failure::Unconfigured),
            (Some(saved), _, _) if saved.windows_input != windows_input || saved.mac_input != mac_input => {
                Some(Failure::InputsMismatch)
            }
            (_, Some(Direction::ToMac), Step::Return) if state.operation != Some(Operation::Switching) => None,
            (_, Some(Direction::ToWindows), Step::WakeMac | Step::ConfirmMac) if state.local_return.is_none() => None,
            (_, Some(Direction::ToWindows), Step::ConfirmMac) if state.local_return == Some((peer.0, exchange.id)) => {
                None
            }
            (_, Some(Direction::ToWindows), Step::SelectWindows)
                if state.local_return == Some((peer.0, exchange.id)) =>
            {
                None
            }
            _ => Some(Failure::Busy),
        };
        if let Some(error) = error {
            drop(state);
            self.reply(exchange, Err(error));
            return;
        }
        if let Some((_, result)) = state.receipts.iter().find(|(entry, _)| *entry == exchange).copied() {
            drop(state);
            self.reply(exchange, result);
            return;
        }
        if let Some(active) = state.inbound {
            drop(state);
            if active != exchange {
                self.reply(exchange, Err(Failure::Busy));
            }
            return;
        }
        state.inbound = Some(exchange);
        drop(state);
        let saved = config.expect("validated display settings");
        let node = self.clone();
        self.inner.rt.spawn_blocking(move || {
            let result = if !node.display_handoff_link(peer.0) {
                Err(Failure::NoDirectLink)
            } else {
                match step {
                    Step::WakeMac => native::wake_mac(&saved),
                    Step::ConfirmMac => native::confirm_mac(&saved),
                    Step::SelectWindows => native::select_windows(&saved),
                    Step::Return => node.switch_to_windows(&saved, exchange.id),
                }
            };
            {
                let mut state = lock(&node.inner.display_handoff);
                if state.receipts.len() == HISTORY {
                    state.receipts.pop_front();
                }
                state.receipts.push_back((exchange, result));
                state.inbound = None;
                if step == Step::Return {
                    state.operation =
                        Some(result.map_or_else(Operation::Failed, |()| Operation::Confirmed(Direction::ToWindows)));
                }
            }
            node.reply(exchange, result);
        });
    }

    fn switch_to_mac(&self, config: &Config, id: u64) -> Result<(), Failure> {
        self.ask(config, id, Step::WakeMac, Duration::from_secs(5))?;
        native::give_to_mac(self.data_dir(), config, || {
            self.ask(config, id, Step::ConfirmMac, Duration::from_secs(13))
        })
    }

    fn switch_to_windows(&self, config: &Config, id: u64) -> Result<(), Failure> {
        if native::restore_windows(self.data_dir(), config)? {
            return Ok(());
        }
        // The Mac DDC write can succeed just as the display connection goes away.
        // Windows' own input and topology readback determines the outcome.
        let requested = self.ask(config, id, Step::SelectWindows, Duration::from_secs(6));
        if native::verify_windows(self.data_dir(), config).is_ok() {
            return Ok(());
        }
        if self.ask(config, id, Step::ConfirmMac, Duration::from_secs(13)).is_ok() {
            native::restore_mac_layout(self.data_dir(), config)?;
            return requested.and(Err(Failure::MonitorUnavailable));
        }
        Err(Failure::RestoreUnverified)
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::snapshot_tests::{Displays, pair, start_with_clip, until};

    #[cfg(windows)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn display_handoff_removes_only_the_duplicate_from_the_live_windows_layout() {
        use crate::{agent_api::layout_api, api::AgentApi};
        use oink_routing::LayoutQuery;

        let dir = tempfile::tempdir().unwrap();
        let left = Displays::new("windows-left");
        let mac = Displays::new("Mi Monitor");
        let a = start_with_clip(
            &oink_test_support::network_config(dir.path().join("win"), "win", 0),
            &left,
            None,
        )
        .await;
        let b = start_with_clip(
            &oink_test_support::network_config(dir.path().join("mac"), "mac", 0),
            &mac,
            None,
        )
        .await;
        pair(&a, &b).await;
        let mut mac_shared = mac.info();
        mac_shared.is_builtin = false;
        let local = a.link_config().unwrap();
        let remote = b.link_config().unwrap();
        remote.initialize_displays(vec![mac_shared.clone()]).unwrap();
        let mut windows_shared = mac_shared.clone();
        windows_shared.key = "Win-Shared".into();
        windows_shared.bounds.x = left.info().bounds.w;
        let config = Config {
            peer: b.id().into(),
            windows_input: 15,
            mac_input: 16,
            hardware: native::Hardware::Windows {
                permanent: left.info().key,
                shared: "win-shared".into(),
            },
            mac_display: None,
        };
        let save = |config: &Config| {
            fs::write(settings(a.data_dir()), serde_json::to_vec(config).unwrap()).unwrap();
            local.refresh_display_handoff_routing();
        };
        let screen = |key: &str| {
            layout_api(&a)
                .unwrap()
                .geometry
                .screens
                .into_iter()
                .any(|entry| entry.key.device.0 == b.id() && entry.key.display == key)
        };
        let dual = || vec![left.info(), windows_shared.clone()];
        save(&config);
        local.initialize_displays(dual()).unwrap();
        until("Mac shared screen suppressed on the Windows desktop", || {
            local.applied().suppressed_handoff_screen.is_some() && !screen(&mac_shared.key)
        })
        .await;
        assert!(
            local
                .applied()
                .layout
                .screens
                .iter()
                .any(|entry| entry.id.device == b.id())
        );
        assert!(!local.router_layout().load().topology.contains_device(b.id()));
        assert!(
            a.group()
                .unwrap()
                .members
                .iter()
                .any(|member| member.device.id.0 == b.id() && member.reachable)
        );

        // Another screen physically attached to the Mac must keep its live route.
        let mut other = mac.info();
        other.key = "mac-built-in".into();
        other.bounds.x = mac_shared.bounds.w;
        remote
            .initialize_displays(vec![mac_shared.clone(), other.clone()])
            .unwrap();
        until("real Mac screen stays available", || screen(&other.key)).await;
        assert!(!screen(&mac_shared.key));
        assert!(local.router_layout().load().topology.contains_device(b.id()));

        local.initialize_displays(vec![left.info()]).unwrap();
        until("Mac input restored after Windows releases shared screen", || {
            screen(&mac_shared.key) && local.applied().suppressed_handoff_screen.is_none()
        })
        .await;

        // Ambiguous model names need the matching monitor UUID; never choose
        // between two otherwise equivalent external displays.
        other.is_builtin = false;
        remote
            .initialize_displays(vec![mac_shared.clone(), other.clone()])
            .unwrap();
        until("two external Mac screens are advertised", || {
            a.device_facts(b.id())
                .and_then(|facts| facts.displays().ok())
                .is_some_and(|displays| {
                    displays.0.len() == 2 && displays.0.iter().all(|display| display.is_builtin() == Ok(false))
                })
        })
        .await;
        local.initialize_displays(dual()).unwrap();
        assert!(screen(&mac_shared.key) && screen(&other.key));
        let mut explicit = config;
        explicit.mac_display = Some(mac_shared.key.clone());
        save(&explicit);
        until("explicit UUID removes only the chosen Mac screen", || {
            !screen(&mac_shared.key)
        })
        .await;
        assert!(screen(&other.key));

        a.shutdown().await;
        b.shutdown().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn display_requests_use_the_paired_link_and_require_matching_local_settings() {
        let a_dir = tempfile::tempdir().unwrap();
        let b_dir = tempfile::tempdir().unwrap();
        let a_net = oink_test_support::network_config(a_dir.path().into(), "handoff-a", 0);
        let b_net = oink_test_support::network_config(b_dir.path().into(), "handoff-b", 0);
        let a = start_with_clip(&a_net, &Displays::new("a"), None).await;
        let b = start_with_clip(&b_net, &Displays::new("b"), None).await;
        let sender = Config {
            peer: b.id().into(),
            windows_input: 15,
            mac_input: 16,
            hardware: native::Hardware::Mac { uuid: String::new() },
            mac_display: None,
        };
        let probe = |id| a.ask(&sender, id, Step::Return, Duration::from_secs(5));

        assert_eq!(probe(1), Err(Failure::NoDirectLink));
        pair(&a, &b).await;
        until("handoff direct capability", || a.display_handoff_link(b.id())).await;
        assert_eq!(probe(2), Err(Failure::Unconfigured));

        // Persist a local opt-in for a different device, then the correct
        // device with the wrong pair of input codes. Neither may run hardware.
        let mut receiver = sender.clone();
        receiver.peer = b.id().into();
        let save = |config: &Config| {
            oink_foundation::storage::atomic_write(&settings(b.data_dir()), &serde_json::to_vec(config).unwrap())
                .unwrap();
        };
        save(&receiver);
        assert_eq!(probe(3), Err(Failure::Unconfigured));
        receiver.peer = a.id().into();
        receiver.mac_input = 17;
        save(&receiver);
        assert_eq!(probe(4), Err(Failure::InputsMismatch));
        assert!(lock(&b.inner.display_handoff).receipts.is_empty());

        a.shutdown().await;
        b.shutdown().await;
    }
}
