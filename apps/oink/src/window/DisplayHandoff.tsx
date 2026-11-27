import { Button } from 'oink-ui';
import { useEffect, useRef, useState } from 'react';
import { inTauri, transport } from '../api/transport';
import type { Device } from '../devices/types';
import { useLanguage } from '../i18n';

type Direction = 'to_mac' | 'to_windows';
type Failure =
    | 'unconfigured' | 'no_direct_link' | 'busy' | 'inputs_mismatch'
    | 'monitor_unavailable' | 'layout_failed' | 'timed_out' | 'restore_unverified' | 'unsupported';

type Status = {
    direction: Direction | null;
    peer: string | null;
    connected: boolean;
    operation: { state: 'idle' | 'switching' } | { state: 'confirmed'; detail: Direction } | { state: 'failed'; detail: Failure };
};

type Command =
    | { action: 'status' | 'switch' | 'disable' }
    | { action: 'configure'; peer: string; windows_input: number; mac_input: number; mac_display: string | null };

function call(command: Command) {
    return transport.call<Status>({ method: 'display_handoff', params: command });
}

export function DisplayHandoff({ active, devices }: { active: boolean; devices: readonly Device[] }) {
    const chinese = useLanguage() === 'zh-Hans';
    const text = (zh: string, en: string) => chinese ? zh : en;
    const [status, setStatus] = useState<Status | null | undefined>();
    const [peer, setPeer] = useState('');
    const [windowsInput, setWindowsInput] = useState('15');
    const [macInput, setMacInput] = useState('16');
    const [display, setDisplay] = useState('');
    const [pending, setPending] = useState(false);
    const [message, setMessage] = useState('');
    const version = useRef(0);
    const commandPending = useRef(false);

    useEffect(() => {
        if (!active || !inTauri) return;
        let stopped = false;
        let timer: ReturnType<typeof setTimeout>;
        async function refresh() {
            const current = version.current;
            if (!commandPending.current) {
                try {
                    const next = await call({ action: 'status' });
                    if (!stopped && version.current === current) setStatus(next);
                } catch {
                    if (!stopped && version.current === current) setStatus(null);
                }
            }
            if (!stopped) timer = setTimeout(() => void refresh(), 500);
        }
        void refresh();
        return () => {
            stopped = true;
            clearTimeout(timer);
        };
    }, [active]);

    async function execute(command: Command) {
        if (commandPending.current) return;
        commandPending.current = true;
        version.current++;
        setPending(true);
        setMessage('');
        try {
            setStatus(await call(command));
        } catch (error) {
            const detail = error && typeof error === 'object' && 'message' in error ? error.message : undefined;
            setMessage(typeof detail === 'string' ? detail : text('切屏请求失败。', 'The display request failed.'));
        } finally {
            commandPending.current = false;
            setPending(false);
        }
    }

    const macSide = status?.direction === 'to_windows';
    const peers = devices.filter(device => device.group !== 'self' && device.os === (macSide ? 'win' : 'mac'));
    const selected = peers.some(device => device.id === peer) ? peer : peers.length === 1 ? peers[0].id : '';
    const windowsCode = Number(windowsInput);
    const macCode = Number(macInput);
    const valid = !!selected && [windowsCode, macCode].every(code => Number.isInteger(code) && code > 0 && code <= 255)
        && windowsCode !== macCode;
    const switching = status?.operation.state === 'switching';

    const errors: Record<Failure, string> = {
        unconfigured: text('请在两台电脑上都设置共享显示器。', 'Configure the shared monitor on both computers.'),
        no_direct_link: text('请确认另一台电脑在线，且两端运行支持切屏的 LAN Desk。', 'Check that the other computer is online over a direct link and running a LAN Desk build with display handoff.'),
        busy: text('另一台电脑正在切屏，请稍后再试。', 'The other computer is already switching the display.'),
        inputs_mismatch: text('两端填写的 Windows 和 Mac 输入源编号要一致。', 'Use the same Windows and Mac input codes on both computers.'),
        monitor_unavailable: text('无法读取共享屏幕，请检查 DDC/CI、输入源和另一台电脑的唤醒状态。', 'Check DDC/CI, monitor input and whether the other computer is awake.'),
        layout_failed: text('Windows 布局切换失败。请检查右屏是否设为主屏。', 'Windows could not change its display layout. Check that the shared right monitor is primary.'),
        timed_out: text('等待对端确认超时。请检查共享屏幕显示的是哪台电脑。', 'The other computer did not confirm the switch. Check which input the shared monitor is displaying.'),
        restore_unverified: text('未能确认恢复结果。请在显示器菜单选择 Windows 输入，再检查 Windows 显示设置。', 'The restored state could not be verified. Select the Windows input in the monitor menu and check Windows Display settings.'),
        unsupported: text('另一台电脑不支持这项切屏操作。', 'The other computer does not support this display operation.'),
    };

    return <>
        <strong>{text('切换共享显示器', 'Switch shared monitor')}</strong>
        {!inTauri || status === null || status?.direction === null
            ? <p>{text('需要支持切屏的 LAN Desk 桌面版。', 'Requires a LAN Desk desktop build with display handoff.')}</p>
            : status === undefined
                ? <p>{text('正在读取切屏设置…', 'Checking display settings…')}</p>
                : status.peer
                    ? <>
                        <div className="lan-desk-setup__actions">
                            <Button size="sm" disabled={pending || switching || !status.connected}
                                onClick={() => void execute({ action: 'switch' })}>
                                {macSide ? text('切回 Windows', 'Return to Windows') : text('切到 Mac', 'Switch to Mac')}
                            </Button>
                            <Button size="sm" variant="ghost" disabled={pending || switching}
                                onClick={() => void execute({ action: 'disable' })}>
                                {text('移除切屏设置', 'Remove display setup')}
                            </Button>
                        </div>
                        {!status.connected && <p>{errors.no_direct_link}</p>}
                        {switching && <p role="status">{text('正在切换共享屏幕…', 'Switching the shared monitor…')}</p>}
                        {status.operation.state === 'confirmed' && <p role="status">{status.operation.detail === 'to_windows'
                            ? text('右屏已切回 Windows，双屏和右侧主屏已恢复。', 'Windows has both displays again, with the shared monitor primary.')
                            : text('共享屏幕已切到 Mac，Windows 只保留左屏。', 'The shared monitor is on Mac. Windows is using the left display.')}</p>}
                        {status.operation.state === 'failed' && <p role="status">{errors[status.operation.detail]}</p>}
                    </>
                    : peers.length === 0
                        ? <p>{text('先配对另一台电脑，再设置共享显示器。', 'Pair the other computer before configuring the shared monitor.')}</p>
                        : <form className="lan-desk-handoff-form" onSubmit={event => {
                            event.preventDefault();
                            if (valid) void execute({
                                action: 'configure',
                                peer: selected,
                                windows_input: windowsCode,
                                mac_input: macCode,
                                mac_display: macSide && display.trim() ? display.trim() : null,
                            });
                        }}>
                            <p>{macSide
                                ? text('先让共享屏幕显示 Mac。需要 m1ddc，只有一块可控外屏时可自动识别。', 'Show the Mac on the shared monitor. Install m1ddc. A single controllable external monitor can be detected automatically.')
                                : text('先让右屏显示 Windows。在系统里扩展两块屏，把右屏设为主屏，并排在左屏右侧。', 'Show Windows on the right monitor. Extend both displays and make the right monitor primary, positioned to the right of the other display.')}</p>
                            <label>{text('另一台电脑', 'Other computer')}
                                <select value={selected} onChange={event => setPeer(event.target.value)}>
                                    {peers.length > 1 && <option value="">{text('选择设备', 'Select a device')}</option>}
                                    {peers.map(device => <option key={device.id} value={device.id}>{device.name}</option>)}
                                </select>
                            </label>
                            <div className="lan-desk-handoff-inputs">
                                <label>{text('Windows 输入编号', 'Windows input code')}
                                    <input required type="number" min="1" max="255" value={windowsInput} onChange={event => setWindowsInput(event.target.value)} />
                                </label>
                                <label>{text('Mac 输入编号', 'Mac input code')}
                                    <input required type="number" min="1" max="255" value={macInput} onChange={event => setMacInput(event.target.value)} />
                                </label>
                            </div>
                            {macSide && <label>{text('共享显示器的 System UUID（可选）', 'Shared monitor System UUID (optional)')}
                                <input value={display} maxLength={36} spellCheck={false} onChange={event => setDisplay(event.target.value)} />
                            </label>}
                            <Button type="submit" size="sm" disabled={pending || !valid}>
                                {text('保存切屏设置', 'Save display setup')}
                            </Button>
                        </form>}
        {message && <p role="alert">{message}</p>}
    </>;
}
