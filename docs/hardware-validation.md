# Windows and Mac hardware validation

CI compiles the native desktop binaries and runs discovery tests. A separate hardware pass is needed to validate input hooks, Finder and Explorer drag operations, audio playback, and recovery when the Mac leaves the network. The development binaries use parts of the upstream native service and extension identity. Test with an independently packaged LAN Desk build once that build is available. When using an upstream package to evaluate the inherited behavior, record its results separately.

Use a Windows 11 PC and an Apple silicon Mac on the same LAN. Pair them once and arrange the screen edges. Leave Windows audio on its normal headphone output. Pause other cross-device keyboard and mouse utilities during the test.

| Test | Expected behavior |
| --- | --- |
| First pair without a fixed address | The device appears in Add device when local discovery is allowed. Confirm the pairing code on both computers. |
| Pointer and keys | Move across the seam in both directions. A held key or mouse button is released when the network disconnects. |
| Files | Drag a small file into an ordinary Finder folder and back into an Explorer folder. Compare the copies with the source using SHA-256. Repeat with a folder and a larger file. |
| One-way system audio | Use Desk setup to set Windows as output and enable Mac forwarding. Play audio on both machines. Hear both through Windows headphones and verify that no Windows sound plays through Mac. |
| Shared monitor over a paired link | Configure both installed LAN Desk builds, then test with no SMB mount or Display Handoff listener. Switch from Windows to Mac and verify the shared monitor's input and Windows' left-only desktop. Return from the Mac and verify Windows restores the previous extended layout with the right display primary. |
| Interrupted monitor handoff | Disconnect the peer before a switch and verify the layout stays in place. Then interrupt confirmation during a switch to Mac and check that Windows retains or restores its previous input and layout. Check that a failed return reports recovery instructions if neither input can be verified. |
| Return to the LAN | Keep Windows running. Disconnect and reconnect the Mac on the same LAN. Observe time to reconnect and retest pointer, file drag, and audio without pairing again. |
| Return with a different address | Repeat after the Mac receives a different address, if the test network permits it. Verify the paired identity is reused. |
| Discovery blocked | If direct peer access is allowed but discovery is blocked, enter the current address manually. With client isolation enabled, neither method can connect. |

Record the build commit, OS versions, network type, elapsed reconnect time, and any failed operation. Logs shared in public issues should omit local paths, device names, and network addresses.
