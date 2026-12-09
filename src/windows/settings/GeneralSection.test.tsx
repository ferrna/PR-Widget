import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { settingsView } from '../../test/fixtures';
import { GeneralSection } from './GeneralSection';

afterEach(() => {
  cleanup();
  clearMocks();
});

describe('GeneralSection', () => {
  it('cambia el intervalo', async () => {
    const user = userEvent.setup();
    const onSettingsChange = vi.fn();
    const updates: unknown[] = [];
    mockIPC((cmd, args) => {
      if (cmd === 'get_autostart') return false;
      if (cmd === 'update_settings') {
        updates.push(args);
        return settingsView({ pollIntervalMinutes: 5 });
      }
      return null;
    });
    render(<GeneralSection settings={settingsView()} onSettingsChange={onSettingsChange} />);

    await user.selectOptions(screen.getByLabelText('Actualizar cada'), '5');

    expect(updates).toEqual([{ patch: { pollIntervalMinutes: 5 } }]);
    await waitFor(() => {
      expect(onSettingsChange).toHaveBeenCalledWith(settingsView({ pollIntervalMinutes: 5 }));
    });
  });

  it('lee y cambia el inicio con el sistema', async () => {
    const user = userEvent.setup();
    const calls: unknown[] = [];
    mockIPC((cmd, args) => {
      if (cmd === 'get_autostart') return false;
      if (cmd === 'set_autostart') {
        calls.push(args);
        return (args as { enabled: boolean }).enabled;
      }
      return null;
    });
    render(<GeneralSection settings={settingsView()} onSettingsChange={vi.fn()} />);
    const checkbox = screen.getByRole('checkbox', { name: 'Iniciar con el sistema' });
    expect(checkbox).toBeDisabled();

    await waitFor(() => expect(checkbox).toBeEnabled());
    expect(checkbox).not.toBeChecked();
    await user.click(checkbox);

    await waitFor(() => expect(checkbox).toBeChecked());
    expect(calls).toEqual([{ enabled: true }]);
  });

  it('si no puede leer el inicio con el sistema, lo deja deshabilitado con el error', async () => {
    mockIPC((cmd) => {
      if (cmd === 'get_autostart') {
        throw {
          code: 'autostart',
          message: 'no se pudo consultar o cambiar el inicio con el sistema: x',
        };
      }
      return null;
    });
    render(<GeneralSection settings={settingsView()} onSettingsChange={vi.fn()} />);

    expect(await screen.findByRole('alert')).toHaveTextContent('inicio con el sistema');
    expect(screen.getByRole('checkbox', { name: 'Iniciar con el sistema' })).toBeDisabled();
  });
});
