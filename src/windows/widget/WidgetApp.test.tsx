import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { SNAPSHOT_EVENT } from '../../ipc/events';
import { card, snapshot } from '../../test/fixtures';
import { WidgetApp } from './WidgetApp';

// Desmontar antes de limpiar los mocks: al desmontar se deja de escuchar eventos, y eso
// usa el mock que `clearMocks` borra.
afterEach(() => {
  cleanup();
  clearMocks();
});

type Call = { cmd: string; args: unknown };

/** Mock base: snapshot de una tarjeta, capa de fondo, expandido; `handler` puede pisarlo. */
function mockBackend(
  handler: (cmd: string, args: unknown) => unknown = () => undefined,
  calls: Call[] = [],
) {
  mockIPC(
    (cmd, args) => {
      calls.push({ cmd, args });
      const answer = handler(cmd, args);
      if (answer !== undefined) return answer;
      if (cmd === 'get_snapshot') return snapshot();
      if (cmd === 'get_layer_mode') return 'bottom';
      if (cmd === 'get_compact') return false;
      return null;
    },
    { shouldMockEvents: true },
  );
  return calls;
}

describe('WidgetApp', () => {
  it('muestra el total, el estado de la sincronización y las tarjetas', async () => {
    mockBackend();

    render(<WidgetApp />);

    expect(await screen.findByRole('button', { name: 'Agrega login' })).toBeInTheDocument();
    expect(screen.getByText('1 pull requests')).toBeInTheDocument();
    expect(screen.getByText('Al día')).toBeInTheDocument();
    expect(screen.getByText('Te toca revisar')).toBeInTheDocument();
  });

  it('el header se puede arrastrar y sus botones no', async () => {
    mockBackend();

    render(<WidgetApp />);

    const header = await screen.findByRole('banner');
    expect(header).toHaveAttribute('data-tauri-drag-region', 'deep');
    // Los botones bloquean el arrastre (son clicables), sin atributo propio.
    expect(within(header).getByRole('button', { name: 'Actualizar' })).not.toHaveAttribute(
      'data-tauri-drag-region',
    );
  });

  it('se actualiza con el evento y un snapshot inicial tardío no lo pisa', async () => {
    let resolveInitial: (value: unknown) => void = () => {};
    let requested = false;
    mockBackend((cmd) => {
      if (cmd !== 'get_snapshot') return undefined;
      requested = true;
      return new Promise((resolve) => {
        resolveInitial = resolve;
      });
    });
    render(<WidgetApp />);
    await waitFor(() => expect(requested).toBe(true));

    await emit(
      SNAPSHOT_EVENT,
      snapshot({
        cards: [card({ title: 'Nuevo', status: 'approved', roles: ['author'] })],
        sync: { phase: 'offline', lastSyncAt: null, nextSyncAt: null, message: 'sin red' },
      }),
    );
    expect(await screen.findByRole('button', { name: 'Nuevo' })).toBeInTheDocument();
    resolveInitial(snapshot({ cards: [card({ title: 'Viejo' })] }));

    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Viejo' })).not.toBeInTheDocument();
    });
    expect(screen.getByText('Aprobado')).toBeInTheDocument();
    expect(screen.getByText('Sin conexión. sin red')).toBeInTheDocument();
  });

  it('abre el PR, colapsa la tarjeta y pide actualizar', async () => {
    const user = userEvent.setup();
    const calls = mockBackend();
    render(<WidgetApp />);

    await user.click(await screen.findByRole('button', { name: 'Agrega login' }));
    await user.click(screen.getByRole('button', { name: 'Ocultar detalles de Agrega login' }));
    await user.click(screen.getByRole('button', { name: 'Actualizar' }));

    const key = '{00000000-0000-4000-8000-0000000000a1}#1';
    expect(calls).toContainEqual({ cmd: 'open_pr', args: { key } });
    expect(calls).toContainEqual({ cmd: 'set_collapsed', args: { key, collapsed: true } });
    expect(calls.map((call) => call.cmd)).toContain('refresh_now');
  });

  it('quita un PR solo después de confirmar', async () => {
    const user = userEvent.setup();
    const calls = mockBackend();
    const removed = () => calls.filter((call) => call.cmd === 'remove_pr');
    render(<WidgetApp />);

    await user.click(await screen.findByRole('button', { name: 'Quitar Agrega login' }));
    expect(screen.getByText('Vuelve a aparecer si piden cambios.')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));
    expect(removed()).toEqual([]);

    await user.click(screen.getByRole('button', { name: 'Quitar Agrega login' }));
    await user.click(screen.getByRole('button', { name: 'Quitar' }));

    await waitFor(() => {
      expect(removed()).toEqual([
        { cmd: 'remove_pr', args: { key: '{00000000-0000-4000-8000-0000000000a1}#1' } },
      ]);
    });
  });

  it('un PR cerrado avisa que no vuelve a aparecer', async () => {
    const user = userEvent.setup();
    mockBackend((cmd) =>
      cmd === 'get_snapshot'
        ? snapshot({ cards: [card({ state: 'DECLINED', status: 'closed' })] })
        : undefined,
    );
    render(<WidgetApp />);

    await user.click(await screen.findByRole('button', { name: 'Quitar Agrega login' }));

    expect(screen.getByText('El PR ya está cerrado: no vuelve a aparecer.')).toBeInTheDocument();
  });

  it('sin tarjetas muestra el estado vacío', async () => {
    mockBackend((cmd) => (cmd === 'get_snapshot' ? snapshot({ cards: [] }) : undefined));

    render(<WidgetApp />);

    expect(await screen.findByText('No hay PRs para mostrar.')).toBeInTheDocument();
  });

  it('compacta el widget: queda el total con los contadores y se guarda', async () => {
    const user = userEvent.setup();
    const calls = mockBackend((cmd) =>
      cmd === 'get_snapshot'
        ? snapshot({
            summary: {
              total: 9,
              approved: 2,
              awaitingApproval: 3,
              toReview: 3,
              changesRequested: 0,
            },
          })
        : undefined,
    );
    render(<WidgetApp />);
    await screen.findByRole('button', { name: 'Agrega login' });

    await user.click(screen.getByRole('button', { name: 'Compactar widget' }));

    expect(screen.queryByRole('button', { name: 'Agrega login' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Actualizar' })).not.toBeInTheDocument();
    expect(screen.getByText('9 pull requests')).toBeInTheDocument();
    expect(screen.getByText('2 aprobados')).toBeInTheDocument();
    expect(screen.getByText('3 esperando aprobación')).toBeInTheDocument();
    expect(screen.getByText('3 por revisar')).toBeInTheDocument();
    expect(screen.queryByText(/cambios pedidos/)).not.toBeInTheDocument();
    expect(calls).toContainEqual({ cmd: 'set_compact', args: { compact: true } });
    expect(screen.getByRole('button', { name: 'Expandir widget' })).toBeInTheDocument();
  });

  it('arranca compacto si así quedó guardado', async () => {
    mockBackend((cmd) => (cmd === 'get_compact' ? true : undefined));

    render(<WidgetApp />);

    expect(await screen.findByRole('button', { name: 'Expandir widget' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Agrega login' })).not.toBeInTheDocument();
  });

  it('si no se puede guardar el modo compacto, vuelve atrás y muestra el error', async () => {
    const user = userEvent.setup();
    mockBackend((cmd) => {
      if (cmd === 'set_compact') {
        throw { code: 'settings_io', message: 'disco lleno' };
      }
      return undefined;
    });
    render(<WidgetApp />);
    await screen.findByRole('button', { name: 'Agrega login' });

    await user.click(screen.getByRole('button', { name: 'Compactar widget' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('disco lleno');
    expect(screen.getByRole('button', { name: 'Compactar widget' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Agrega login' })).toBeInTheDocument();
  });

  it('muestra el error de un comando', async () => {
    const user = userEvent.setup();
    mockBackend((cmd) => {
      if (cmd === 'open_settings') {
        throw { code: 'window', message: 'no se pudo crear la ventana' };
      }
      return undefined;
    });
    render(<WidgetApp />);

    await user.click(await screen.findByRole('button', { name: 'Configuración' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('no se pudo crear la ventana');
  });

  it('avisa que el token vence pronto y abre la configuración', async () => {
    const user = userEvent.setup();
    const calls = mockBackend((cmd) =>
      cmd === 'get_snapshot' ? snapshot({ tokenExpiresInDays: 3 }) : undefined,
    );
    render(<WidgetApp />);

    expect(await screen.findByRole('status')).toHaveTextContent('El token vence en 3 días.');
    await user.click(screen.getByRole('button', { name: 'Renovarlo' }));

    expect(calls.map((call) => call.cmd)).toContain('open_settings');
  });

  it('lejos del vencimiento no muestra aviso', async () => {
    mockBackend((cmd) =>
      cmd === 'get_snapshot' ? snapshot({ tokenExpiresInDays: 30 }) : undefined,
    );
    render(<WidgetApp />);

    await screen.findByText('Agrega login');
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
  });
});
