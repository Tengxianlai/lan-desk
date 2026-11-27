# LAN Desk

[简体中文](README.zh-CN.md)

A desktop app for a Windows PC and a Mac on the same desk. Move the pointer across native displays, drag files between Finder and Explorer, and play Mac audio through headphones attached to Windows.

**Source preview.** LAN Desk is a modified distribution of [Oink](https://github.com/oinkvm/oink) 0.3.7. It inherits the native input, file dragging, audio, encrypted pairing, and local discovery engines. This repository currently publishes source and checks. A LAN Desk installer and physical two-device verification are pending.

## At the desk

1. Join a LAN that permits the two computers to reach each other. Open **Add device**, pair, and arrange the screen edges as they sit on your desk.
2. In **Desk setup**, choose **Set Windows as output**, then **Enable Mac forwarding**. Keep the headphones selected on Windows. Microphone sharing is a separate control.
3. Drag a small file in each direction. Play a Mac video and check the sound at the Windows headphones. Take the Mac off Wi-Fi, let it rejoin, and check that the paired device comes back online.

The app uses a peer connection for transfers. Discovery does not require fixed addresses or a mounted share. Some Wi-Fi networks isolate clients even when they show the same network name. If discovery is blocked but the two machines can still communicate, enter the other machine's current address manually.

### Shared monitor

LAN Desk switches a dual-input DDC/CI monitor over the existing authenticated, direct connection between paired devices. Both computers must run a LAN Desk build with display handoff. The monitor stays directly connected to both computers.

1. On Windows, show its input on the shared right monitor. Extend the two displays and set the right monitor as primary. In **Desk setup → Switch shared monitor**, select the paired Mac, enter the two DDC input codes and save.
2. Select the Mac input using the monitor menu. On an Apple silicon Mac, install [m1ddc](https://github.com/waydabber/m1ddc) and configure the same pair of input codes in **Desk setup**. If more than one display is detected, enter the shared monitor's System UUID from `m1ddc display list detailed`.
3. Click **Return to Windows** on the Mac, and then **Switch to Mac** on Windows. Windows saves and restores the dual-display layout. While the right screen shows the Mac, Windows uses its left monitor alone.

DisplayPort 1 and 2 commonly use codes 15 and 16. Keep the Mac awake and reachable, especially with the lid closed. If a connection or monitor cannot confirm a switch, use the monitor's own input menu and Windows Display settings to recover. The feature uses no SMB share or separate network listener.

## Developing

The desktop UI uses React and Tauri. The platform engines are Rust plus native components. Use the Node and npm versions in [package.json](package.json) and the Rust toolchain in [rust-toolchain.toml](rust-toolchain.toml).

~~~sh
npm ci
npm run -w apps/oink typecheck
npm run -w apps/oink test
npm run -w apps/oink build
~~~

The frontend dev server is available via npm run -w apps/oink dev. Native pairing, input hooks, audio capture, and Finder/Explorer dragging require the desktop shell and platform permissions. The initial hardware targets are Apple silicon with macOS 14.2+ and x64 Windows 11. The upstream build tools remain in the source tree; this repository leaves the upstream release and signing workflows disabled.

See [Windows and Mac hardware validation](docs/hardware-validation.md) for the test cases and expected behavior.

## Changes in this derivative

- Added the desk setup panel and Mac-to-Windows audio shortcuts using the existing device controls.
- Changed the display name, UI bundle identifier, and default local user data directories.
- Disabled the upstream update feed and automatic sponsor request. No telemetry endpoint is configured for this repository.
- Retained the peer transport, native file dragging, and audio engine. Reconnection after a Wi-Fi change is a hardware validation target.

To try the inherited features while the derivative installer is pending, use the separate [upstream 0.3.7 release](https://github.com/oinkvm/oink/releases/tag/v0.3.7). Use one cross-device keyboard/mouse sharing application at a time during testing.

## Licensing and provenance

Original work: Oink by Hachiwii and its contributors. LAN Desk is independently maintained and has been modified from upstream commit `3e663a654b328193cef072972d4f26e32846cd09`. Original attribution is retained in [NOTICE](NOTICE). The derivative is distributed under [GPL-3.0-only](LICENSE) with [additional terms](LICENSE-ADDITIONAL-TERMS.md). Dependencies retain their [third-party licenses](THIRD_PARTY_LICENSES.md).
