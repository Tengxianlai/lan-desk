//! Bundle identities used by the packaged Mac helpers.

pub const IS_LAN_DESK: bool = option_env!("LANDESK_MACOS_TEAM_ID").is_some();
pub const TEAM_ID: &str = match option_env!("LANDESK_MACOS_TEAM_ID") {
    Some(team) => team,
    None => "893V37X2CW",
};
pub const BUNDLE_ID: &str = if IS_LAN_DESK {
    "io.github.tengxianlai.landesk"
} else {
    "com.hachiwii.oink"
};
pub const APP_NAME: &str = if IS_LAN_DESK { "LAN Desk.app" } else { "Oink.app" };
pub const INSTALLED_APP: &str = if IS_LAN_DESK {
    "/Applications/LAN Desk.app"
} else {
    "/Applications/Oink.app"
};
pub const PROVIDER_ID: &str = if IS_LAN_DESK {
    "io.github.tengxianlai.landesk.fileprovider"
} else {
    "com.hachiwii.oink.fileprovider"
};
pub const PROVIDER_DOMAIN: &str = if IS_LAN_DESK { "landesk-files" } else { "oink-files" };
pub const FINDER_SYNC_ID: &str = if IS_LAN_DESK {
    "io.github.tengxianlai.landesk.findersync"
} else {
    "com.hachiwii.oink.findersync"
};
