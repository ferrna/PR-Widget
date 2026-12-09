import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { snapshot } from '../../test/fixtures';
import { WidgetApp } from './WidgetApp';

// Desmontar antes de limpiar los mocks: al desmontar se deja de escuchar eventos, y eso
// usa el mock que `clearMocks` borra.
afterEach(() => {
  cleanup();
  clearMocks();
});

/** Mock base: snapshot vacío y eventos simulados; `handler` responde el resto. */
function mockBackend(handler: (cmd: string, args: unknown) => unknown) {
  mockIPC((cmd, args) => (cmd === 'get_snapshot' ? snapshot({ cards: [] }) : handler(cmd, args)), {
    shouldMockEvents: true,
  });
}

describe('WidgetApp (vista provisoria)', () => {
  it('muestra la capa actual que informa Rust', async () => {
    mockBackend((cmd) => (cmd === 'get_layer_mode' ? 'top' : null));

    render(<WidgetApp />);

    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Siempre encima' })).toBeChecked();
    });
  });

  it('muestra el estado de la sincronización', async () => {
    mockBackend(() => 'bottom');

    render(<WidgetApp />);

    expect(await screen.findByText('Al día')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Pull requests (0)' })).toBeInTheDocument();
  });

  it('cambia la capa invocando set_layer_mode', async () => {
    const user = userEvent.setup();
    const setCalls: unknown[] = [];
    mockBackend((cmd, args) => {
      if (cmd === 'get_layer_mode') {
        return 'bottom';
      }
      if (cmd === 'set_layer_mode') {
        setCalls.push(args);
      }
      return null;
    });
    render(<WidgetApp />);
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Fondo (detrás de las ventanas)' })).toBeChecked();
    });

    await user.click(screen.getByRole('radio', { name: 'Siempre encima' }));

    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Siempre encima' })).toBeChecked();
    });
    expect(setCalls).toEqual([{ mode: 'top' }]);
  });

  it('si Rust falla, muestra el error y mantiene la capa', async () => {
    const user = userEvent.setup();
    mockBackend((cmd) => {
      if (cmd === 'set_layer_mode') {
        throw { code: 'window', message: 'No se pudo aplicar la capa.' };
      }
      return cmd === 'get_layer_mode' ? 'bottom' : null;
    });
    render(<WidgetApp />);
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Fondo (detrás de las ventanas)' })).toBeChecked();
    });

    await user.click(screen.getByRole('radio', { name: 'Siempre encima' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('No se pudo aplicar la capa.');
    expect(screen.getByRole('radio', { name: 'Fondo (detrás de las ventanas)' })).toBeChecked();
  });

  it('abre el modal de prueba y registra la cancelación', async () => {
    const user = userEvent.setup();
    mockBackend((cmd) => (cmd === 'get_layer_mode' ? 'bottom' : null));
    render(<WidgetApp />);

    await user.click(screen.getByRole('button', { name: 'Abrir modal de prueba' }));
    expect(screen.getByRole('dialog', { name: '¿Quitar este PR del escritorio?' })).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));

    expect(await screen.findByText('Última acción: cancelado')).toBeInTheDocument();
  });
});
