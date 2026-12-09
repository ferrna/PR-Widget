import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { WidgetApp } from './WidgetApp';

afterEach(() => {
  clearMocks();
});

describe('WidgetApp (Hito 1)', () => {
  it('muestra la capa actual que informa Rust', async () => {
    mockIPC((cmd) => (cmd === 'get_layer_mode' ? 'top' : null));

    render(<WidgetApp />);

    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Siempre encima' })).toBeChecked();
    });
  });

  it('cambia la capa invocando set_layer_mode', async () => {
    const user = userEvent.setup();
    const setCalls: unknown[] = [];
    mockIPC((cmd, args) => {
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
    mockIPC((cmd) => {
      if (cmd === 'get_layer_mode') {
        return 'bottom';
      }
      throw { code: 'window', message: 'No se pudo aplicar la capa.' };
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
    mockIPC((cmd) => (cmd === 'get_layer_mode' ? 'bottom' : null));
    render(<WidgetApp />);

    await user.click(screen.getByRole('button', { name: 'Abrir modal de prueba' }));
    expect(screen.getByRole('dialog', { name: '¿Quitar este PR del escritorio?' })).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));

    expect(await screen.findByText('Última acción: cancelado')).toBeInTheDocument();
  });
});
