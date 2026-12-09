import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { SNAPSHOT_EVENT } from '../../ipc/events';
import { card, snapshot } from '../../test/fixtures';
import { SnapshotPanel } from './SnapshotPanel';

// Desmontar antes de limpiar los mocks: al desmontar se deja de escuchar eventos, y eso
// usa el mock que `clearMocks` borra.
afterEach(() => {
  cleanup();
  clearMocks();
});

describe('SnapshotPanel', () => {
  it('muestra el snapshot inicial y se actualiza con el evento', async () => {
    mockIPC((cmd) => (cmd === 'get_snapshot' ? snapshot() : null), { shouldMockEvents: true });

    render(<SnapshotPanel />);

    expect(await screen.findByRole('button', { name: 'Agrega login' })).toBeInTheDocument();
    expect(screen.getByText('acme/web · Revisor')).toBeInTheDocument();
    expect(screen.getByText('Al día')).toBeInTheDocument();

    await emit(
      SNAPSHOT_EVENT,
      snapshot({
        cards: [card({ title: 'Otro PR', roles: ['author', 'reviewer'], state: 'DECLINED' })],
        sync: { phase: 'offline', lastSyncAt: null, nextSyncAt: null, message: 'sin red' },
      }),
    );

    expect(await screen.findByRole('button', { name: 'Otro PR' })).toBeInTheDocument();
    expect(screen.getByText('acme/web · Autor y Revisor · Rechazado')).toBeInTheDocument();
    expect(screen.getByText('Sin conexión. sin red')).toBeInTheDocument();
  });

  it('abre el PR por clave y pide actualizar', async () => {
    const user = userEvent.setup();
    const calls: Array<{ cmd: string; args: unknown }> = [];
    mockIPC(
      (cmd, args) => {
        calls.push({ cmd, args });
        return cmd === 'get_snapshot' ? snapshot() : null;
      },
      { shouldMockEvents: true },
    );
    render(<SnapshotPanel />);

    await user.click(await screen.findByRole('button', { name: 'Agrega login' }));
    await user.click(screen.getByRole('button', { name: 'Actualizar' }));

    expect(calls).toContainEqual({
      cmd: 'open_pr',
      args: { key: '{00000000-0000-4000-8000-0000000000a1}#1' },
    });
    expect(calls.map((call) => call.cmd)).toContain('refresh_now');
  });

  it('quita un PR solo después de confirmar', async () => {
    const user = userEvent.setup();
    const removed: unknown[] = [];
    mockIPC(
      (cmd, args) => {
        if (cmd === 'remove_pr') removed.push(args);
        return cmd === 'get_snapshot' ? snapshot() : null;
      },
      { shouldMockEvents: true },
    );
    render(<SnapshotPanel />);

    await user.click(await screen.findByRole('button', { name: 'Quitar Agrega login' }));
    expect(screen.getByText('Vuelve a aparecer si piden cambios.')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));
    expect(removed).toEqual([]);

    await user.click(screen.getByRole('button', { name: 'Quitar Agrega login' }));
    await user.click(screen.getByRole('button', { name: 'Quitar' }));

    await waitFor(() => {
      expect(removed).toEqual([{ key: '{00000000-0000-4000-8000-0000000000a1}#1' }]);
    });
  });

  it('muestra el error de un comando', async () => {
    const user = userEvent.setup();
    mockIPC(
      (cmd) => {
        if (cmd === 'open_settings') {
          throw { code: 'window', message: 'no se pudo crear la ventana' };
        }
        return cmd === 'get_snapshot' ? snapshot({ cards: [] }) : null;
      },
      { shouldMockEvents: true },
    );
    render(<SnapshotPanel />);

    await user.click(await screen.findByRole('button', { name: 'Configuración' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('no se pudo crear la ventana');
  });

  it('un snapshot inicial que llega después de un evento no lo pisa', async () => {
    let requested = false;
    let resolveInitial: (value: unknown) => void = () => {};
    mockIPC(
      (cmd) => {
        if (cmd !== 'get_snapshot') return null;
        requested = true;
        return new Promise((resolve) => {
          resolveInitial = resolve;
        });
      },
      { shouldMockEvents: true },
    );
    render(<SnapshotPanel />);
    // `get_snapshot` se pide recién después de suscribirse al evento.
    await waitFor(() => expect(requested).toBe(true));

    await emit(SNAPSHOT_EVENT, snapshot({ cards: [card({ title: 'Nuevo' })] }));
    expect(await screen.findByRole('button', { name: 'Nuevo' })).toBeInTheDocument();
    resolveInitial(snapshot({ cards: [card({ title: 'Viejo' })] }));

    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Viejo' })).not.toBeInTheDocument();
    });
    expect(screen.getByRole('button', { name: 'Nuevo' })).toBeInTheDocument();
  });
});
