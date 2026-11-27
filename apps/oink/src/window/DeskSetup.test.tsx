// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { OinkProvider } from 'oink-ui';
import { afterEach, beforeAll, expect, it, vi } from 'vitest';
import { setLanguage } from '../i18n';
import type { Device } from '../devices/types';
import { DeskSetup } from './DeskSetup';

const pc = { id: 'pc', name: 'PC', os: 'win', group: 'self', speaker: { mode: 'unused', canMakeExit: true } } as Device;
const mac = { id: 'mac', name: 'Mac', os: 'mac', group: 'online', speaker: { mode: 'unused' }, actionability: { speaker: 'invoke' } } as Device;

beforeAll(() => {
    Object.defineProperty(window, 'matchMedia', { value: () => ({ matches: false, addEventListener() {}, removeEventListener() {} }) });
    vi.stubGlobal('ResizeObserver', class { observe() {} unobserve() {} disconnect() {} });
});
afterEach(cleanup);

it('selects the Windows output before offering to forward Mac audio', async () => {
    setLanguage('en');
    const onAudio = vi.fn();
    const view = render(<OinkProvider defaultMotion="reduced"><DeskSetup devices={[pc, mac]} container={null} onAudio={onAudio}/></OinkProvider>);
    fireEvent.click(screen.getByRole('button', { name: 'Desk setup' }));
    const output = await screen.findByRole('button', { name: 'Set Windows as output' });
    const forwarding = screen.getByRole<HTMLButtonElement>('button', { name: 'Enable Mac forwarding' });
    expect(forwarding.disabled).toBe(true);
    fireEvent.click(output);
    expect(onAudio).toHaveBeenCalledExactlyOnceWith('pc', 'exit');

    const receiving: Device = { ...pc, speaker: { ...pc.speaker, mode: 'exit' } };
    view.rerender(<OinkProvider defaultMotion="reduced"><DeskSetup devices={[receiving, mac]} container={null} onAudio={onAudio}/></OinkProvider>);
    fireEvent.click(screen.getByRole('button', { name: 'Enable Mac forwarding' }));
    expect(onAudio.mock.calls).toEqual([['pc', 'exit'], ['mac', 'forwarding']]);
});

it('keeps both audio controls disabled when the paired Mac is offline', async () => {
    setLanguage('en');
    const offline: Device = { ...mac, group: 'offline' };
    render(<OinkProvider defaultMotion="reduced"><DeskSetup devices={[pc, offline]} container={null} onAudio={vi.fn()}/></OinkProvider>);
    fireEvent.click(screen.getByRole('button', { name: 'Desk setup' }));
    expect((await screen.findByRole<HTMLButtonElement>('button', { name: 'Set Windows as output' })).disabled).toBe(true);
    expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Enable Mac forwarding' }).disabled).toBe(true);
});
