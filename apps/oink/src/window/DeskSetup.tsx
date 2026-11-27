import { useState } from 'react';
import { Button, Dialog } from 'oink-ui';
import type { Device } from '../devices/types';
import { useLanguage } from '../i18n';
import { DisplayHandoff } from './DisplayHandoff';

type AudioMode = 'exit' | 'forwarding';

function isReceiver(device: Device) {
    return device.speaker.configuredMode === 'receiver' || device.speaker.mode === 'exit';
}

function isSender(device: Device) {
    return device.speaker.configuredMode === 'source' || device.speaker.mode === 'forwarding';
}

export function DeskSetup({ devices, container, pending = false, onAudio }: {
    devices: readonly Device[];
    container: HTMLElement | null;
    pending?: boolean;
    onAudio: (device: string, mode: AudioMode) => void;
}) {
    const [open, setOpen] = useState(false);
    const chinese = useLanguage() === 'zh-Hans';
    const text = (zh: string, en: string) => chinese ? zh : en;
    const pc = devices.length === 2 ? devices.find(device => device.os === 'win') : undefined;
    const mac = devices.length === 2 ? devices.find(device => device.os === 'mac') : undefined;
    const online = !!pc && !!mac && [pc, mac].every(device => device.group !== 'offline' && !device.paused);
    const windowsOutput = !!pc && isReceiver(pc);
    const macSource = !!mac && isSender(mac);
    const title = text('桌面设置', 'Desk setup');

    return <>
        <Button variant="ghost" size="sm" onClick={() => setOpen(true)}>{title}</Button>
        <Dialog open={open} onOpenChange={setOpen} container={container} size={460} title={title}
            actions={<Button onClick={() => setOpen(false)}>{text('完成', 'Done')}</Button>}>
            <ol className="lan-desk-setup">
                <li>
                    <strong>{text('配对 Windows 和 Mac', 'Pair Windows and Mac')}</strong>
                    <p>{text('两台电脑接入同一个能互相访问的局域网，在「添加设备」里配对。返回这个网络后，查看设备是否重新上线。', 'Join the same reachable LAN and pair in Add device. When you return to this network, check whether your paired device comes back online.')}</p>
                    {pc && mac && <p aria-live="polite">{pc.name} · {mac.name} — {online ? text('在线', 'Online') : text('离线或已暂停', 'Offline or paused')}</p>}
                </li>
                <li>
                    <strong>{text('衔接鼠标和文件拖放', 'Arrange pointer and file handoff')}</strong>
                    <p>{text('按实际位置排列显示器并让边缘相接。分别从资源管理器和 Finder 拖一个测试文件到对面的文件夹。', 'Arrange the screens as they sit on your desk and bring their edges together. Drag a test file from Explorer and from Finder to a folder on the other screen.')}</p>
                </li>
                <li>
                    <strong>{text('只把 Mac 的声音送到 Windows', 'Send Mac audio to Windows')}</strong>
                    <p>{text('先设 Windows 为音频出口，再开启 Mac 转发。耳机保持接在 Windows，麦克风单独控制。', 'Make Windows the audio output, then enable Mac forwarding. Keep your headphones connected to Windows. Microphones are controlled separately.')}</p>
                    {pc && mac ? <div className="lan-desk-setup__actions">
                        <Button size="sm" disabled={pending || !online || windowsOutput || !pc.speaker.canMakeExit}
                            onClick={() => onAudio(pc.id, 'exit')}>
                            {windowsOutput ? text('Windows 已是音频出口', 'Windows is the output') : text('设 Windows 为音频出口', 'Set Windows as output')}
                        </Button>
                        <Button size="sm" disabled={pending || !online || !windowsOutput || macSource || mac.actionability?.speaker !== 'invoke'}
                            onClick={() => onAudio(mac.id, 'forwarding')}>
                            {macSource ? text('Mac 已启用转发', 'Mac forwarding enabled') : text('开启 Mac 转发', 'Enable Mac forwarding')}
                        </Button>
                    </div> : <p>{text('配对组里只有一台 Windows 和一台 Mac 时，这里会显示快捷按钮。其它布局可以从设备菜单配置。', 'The shortcut buttons appear for a group with one Windows PC and one Mac. Use the device menu for other layouts.')}</p>}
                </li>
                <li>
                    <DisplayHandoff active={open} devices={devices} />
                </li>
            </ol>
        </Dialog>
    </>;
}
