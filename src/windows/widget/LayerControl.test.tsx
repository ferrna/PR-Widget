import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { LayerControl } from './LayerControl';

afterEach(() => {
  cleanup();
  clearMocks();
});

describe('LayerControl', () => {
  it('colapsado por defecto: dos íconos con la capa actual marcada', async () => {
    mockIPC((cmd) => (cmd === 'get_layer_mode' ? 'top' : null));

    render(<LayerControl />);

    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Siempre encima' })).toHaveAttribute(
        'aria-pressed',
        'true',
      );
    });
    expect(screen.getByRole('button', { name: 'Fondo (detrás de las ventanas)' })).toHaveAttribute(
      'aria-pressed',
      'false',
    );
    expect(screen.queryByRole('radio')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Ver opciones de capa' })).toHaveAttribute(
      'aria-expanded',
      'false',
    );
  });

  it('cambia la capa desde los íconos', async () => {
    const user = userEvent.setup();
    const calls: unknown[] = [];
    mockIPC((cmd, args) => {
      if (cmd === 'set_layer_mode') calls.push(args);
      return cmd === 'get_layer_mode' ? 'bottom' : null;
    });
    render(<LayerControl />);
    const top = screen.getByRole('button', { name: 'Siempre encima' });
    await waitFor(() => expect(top).toBeEnabled());

    await user.click(top);

    await waitFor(() => expect(top).toHaveAttribute('aria-pressed', 'true'));
    expect(calls).toEqual([{ mode: 'top' }]);
  });

  it('expandido muestra las opciones con su descripción', async () => {
    const user = userEvent.setup();
    const calls: unknown[] = [];
    mockIPC((cmd, args) => {
      if (cmd === 'set_layer_mode') calls.push(args);
      return cmd === 'get_layer_mode' ? 'bottom' : null;
    });
    render(<LayerControl />);

    await user.click(screen.getByRole('button', { name: 'Ver opciones de capa' }));

    await waitFor(() => {
      expect(screen.getByRole('radio', { name: /Fondo \(detrás de las ventanas\)/ })).toBeChecked();
    });
    expect(screen.getByText('Queda sobre todas las ventanas.')).toBeInTheDocument();
    await user.click(screen.getByRole('radio', { name: /Siempre encima/ }));
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: /Siempre encima/ })).toBeChecked();
    });
    expect(calls).toEqual([{ mode: 'top' }]);
    expect(screen.getByRole('button', { name: 'Ocultar opciones de capa' })).toHaveAttribute(
      'aria-expanded',
      'true',
    );
  });

  it('si Rust falla, muestra el error y mantiene la capa', async () => {
    const user = userEvent.setup();
    mockIPC((cmd) => {
      if (cmd === 'set_layer_mode') {
        throw { code: 'window', message: 'No se pudo aplicar la capa.' };
      }
      return cmd === 'get_layer_mode' ? 'bottom' : null;
    });
    render(<LayerControl />);
    const top = screen.getByRole('button', { name: 'Siempre encima' });
    await waitFor(() => expect(top).toBeEnabled());

    await user.click(top);

    expect(await screen.findByRole('alert')).toHaveTextContent('No se pudo aplicar la capa.');
    expect(screen.getByRole('button', { name: 'Fondo (detrás de las ventanas)' })).toHaveAttribute(
      'aria-pressed',
      'true',
    );
  });
});
