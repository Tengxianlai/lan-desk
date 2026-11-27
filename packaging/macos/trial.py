#!/usr/bin/env python3
"""Assemble the Apple silicon display handoff trial and smoke-test its backend."""
import argparse
import hashlib
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'build-support'))
from macos_launch_smoke import launch_smoke
from payload import copy_notices

PRODUCT = 'LAN Desk'
BUNDLE_ID = 'io.github.tengxianlai.landesk'
ICON = ROOT / 'apps/oink/src-tauri/icons/icon.icns'
HANDOFF_LICENSE = ROOT / 'crates/oink-agent/src/display_handoff/LICENSE-DisplayHandoff'


def run(*args):
    subprocess.run(args, check=True)


def bundle(path, identifier, executable, binaries, version, build, host=False):
    contents = path / 'Contents'
    macos = contents / 'MacOS'
    resources = contents / 'Resources'
    macos.mkdir(parents=True)
    resources.mkdir()
    for name, binary in binaries.items():
        run('lipo', '-verify_arch', 'arm64', binary)
        shutil.copy2(binary, macos / name)
    shutil.copy2(ICON, resources / 'icon.icns')

    info = dict(CFBundleIdentifier=identifier, CFBundleExecutable=executable,
                CFBundleName=PRODUCT, CFBundleDisplayName=PRODUCT, CFBundlePackageType='APPL',
                CFBundleShortVersionString=version, CFBundleVersion=build,
                CFBundleIconFile='icon.icns', LSMinimumSystemVersion='14.2', LSUIElement=True,
                NSHighResolutionCapable=True, CFBundleDevelopmentRegion='en',
                CFBundleLocalizations=['en', 'zh-Hans'])
    if host:
        info.update(NSBonjourServices=['_oink._udp'],
                    NSLocalNetworkUsageDescription='LAN Desk connects your paired computers on the local network.',
                    NSAudioCaptureUsageDescription='LAN Desk shares system audio with your chosen computer.',
                    NSMicrophoneUsageDescription='LAN Desk shares your microphone only when enabled.')
    with (contents / 'Info.plist').open('wb') as file:
        plistlib.dump(info, file)
    return macos, resources


def sign(path, identifier):
    run('codesign', '--force', '--sign', '-', '--timestamp=none', '--identifier', identifier, path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binaries', required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    version = os.environ['OINK_RELEASE_VERSION']
    build = os.environ['OINK_RELEASE_BUILD']
    ui_id = os.environ['LANDESK_MACOS_UI_ID']
    if ui_id != BUNDLE_ID + '.ui':
        parser.error('the UI bundle ID must match the one compiled into the backend')

    app = args.output / 'LAN Desk.app'
    app_mac, resources = bundle(app, BUNDLE_ID, 'oink-backend', {
        role: args.binaries / role for role in ('oink-backend', 'oink-agent', 'oink-crash-collector')
    }, version, build, host=True)
    # The backend opens this nested helper at its existing relative path.
    ui = app / 'Contents/Helpers/Oink.app'
    bundle(ui, ui_id, 'oink', {'oink': args.binaries / 'oink'}, version, build)
    copy_notices(resources)
    shutil.copy2(HANDOFF_LICENSE, resources / 'LICENSE-DisplayHandoff')
    shutil.copytree(resources, ui / 'Contents/Resources', dirs_exist_ok=True)

    sign(app_mac / 'oink-agent', BUNDLE_ID + '.agent')
    sign(app_mac / 'oink-crash-collector', BUNDLE_ID + '.crash-collector')
    sign(ui, ui_id)
    sign(app, BUNDLE_ID)
    run('codesign', '--verify', '--deep', '--strict', app)
    launch_smoke(app_mac / 'oink-backend')

    archive = args.output / 'LAN-Desk-display-trial-macos-arm64.zip'
    run('ditto', '-c', '-k', '--keepParent', app, archive)
    with archive.open('rb') as file:
        sha = hashlib.file_digest(file, 'sha256').hexdigest()
    (args.output / 'SHA256SUMS').write_text(f'{sha}  {archive.name}\n', encoding='ascii')


if __name__ == '__main__':
    main()
