// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { OinkProvider } from 'oink-ui';
import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import type { Device } from '../devices/types';
import { setLanguage } from '../i18n';
import { DisplayHandoff } from './DisplayHandoff';

const native = vi.hoisted(() => ({ call: vi.fn() }));
vi.mock('../api/transport', () => ({ transport: native, inTauri: true }));

const mac = { id: 'mac', name: 'Mac', group: 'online', os: 'mac' } as Device;
const windows = { id: 'windows', name: 'Windows', group: 'online', os: 'win' } as Device;
const ready = { direction: 'to_mac', peer: mac.id, connected: true, operation: { state: 'idle' } };

beforeAll(() => {
    Object.defineProperty(window, 'matchMedia', { value: () => ({ matches: false, addEventListener() {}, removeEventListener() {} }) });
});
beforeEach(() => {
    setLanguage('en');
    native.call.mockReset();
});
afterEach(cleanup);

function show(devices: readonly Device[]) {
    render(<OinkProvider defaultMotion="reduced"><DisplayHandoff active devices={devices} /></OinkProvider>);
}

it('waits for the Windows service to verify both the Mac input and single-display layout', async () => {
    native.call.mockResolvedValueOnce(ready)
        .mockResolvedValueOnce({ ...ready, operation: { state: 'switching' } })
        .mockResolvedValue({ ...ready, operation: { state: 'confirmed', detail: 'to_mac' } });
    show([mac]);
    const button = await screen.findByRole<HTMLButtonElement>('button', { name: 'Switch to Mac' });
    fireEvent.click(button);
    expect(native.call).toHaveBeenLastCalledWith({ method: 'display_handoff', params: { action: 'switch' } });
    expect(await screen.findByText('Switching the shared monitor…')).toBeTruthy();
    expect(button.disabled).toBe(true);
    expect(await screen.findByText(/Windows is using the left display/)).toBeTruthy();
});

it('keeps the Mac return button disabled without a compatible direct peer', async () => {
    native.call.mockResolvedValue({
        ...ready, direction: 'to_windows', peer: windows.id, connected: false,
    });
    show([windows]);
    expect((await screen.findByRole<HTMLButtonElement>('button', { name: 'Return to Windows' })).disabled).toBe(true);
});

it('configures distinct inputs for the selected paired peer', async () => {
    native.call.mockResolvedValueOnce({ ...ready, peer: null, connected: false }).mockResolvedValue(ready);
    show([mac]);
    const save = await screen.findByRole<HTMLButtonElement>('button', { name: 'Save display setup' });
    const macInput = screen.getByLabelText('Mac input code');
    fireEvent.change(macInput, { target: { value: '15' } });
    expect(save.disabled).toBe(true);
    fireEvent.change(macInput, { target: { value: '16' } });
    fireEvent.click(save);
    expect(native.call).toHaveBeenLastCalledWith({
        method: 'display_handoff',
        params: { action: 'configure', peer: 'mac', windows_input: 15, mac_input: 16, mac_display: null },
    });
    expect(await screen.findByRole('button', { name: 'Switch to Mac' })).toBeTruthy();
});
