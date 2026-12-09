import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
import { settingsView } from '../../test/fixtures';
import { NotificationsSection } from './NotificationsSection';

afterEach(() => {
  cleanup();
  clearMocks();
});

/** La sección con la configuración en estado, como en la ventana. */
function Harness() {
  const [settings, setSettings] = useState(settingsView());
  return <NotificationsSection settings={settings} onSettingsChange={setSettings} />;
}

/** `update_settings` responde con las preferencias enviadas y anota cada parche. */
function mockUpdates(updates: unknown[]) {
  mockIPC((cmd, args) => {
    if (cmd === 'update_settings') {
      updates.push(args);
      const patch = (args as { patch: { notifications: SettingsView['notifications'] } }).patch;
      return settingsView({ notifications: patch.notifications });
    }
    return null;
  });
}

describe('NotificationsSection', () => {
  it('guarda las preferencias de notificaciones y apaga los tipos con el general', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockUpdates(updates);
    render(<Harness />);

    await user.click(await screen.findByRole('checkbox', { name: 'Piden cambios en un PR mío' }));
    await waitFor(() => {
      expect(
        screen.getByRole('checkbox', { name: 'Piden cambios en un PR mío' }),
      ).not.toBeChecked();
    });
    await user.click(screen.getByRole('checkbox', { name: 'Mostrar notificaciones del sistema' }));

    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'Me piden revisar un PR' })).toBeDisabled();
    });
    expect(updates).toEqual([
      {
        patch: {
          notifications: {
            enabled: true,
            reviewRequested: true,
            changesRequested: false,
            closed: true,
            sound: true,
          },
        },
      },
      {
        patch: {
          notifications: {
            enabled: false,
            reviewRequested: true,
            changesRequested: false,
            closed: true,
            sound: true,
          },
        },
      },
    ]);
  });

  it('silencia el sonido y lo deshabilita con el general apagado', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockUpdates(updates);
    render(<Harness />);

    const sound = await screen.findByRole('checkbox', { name: 'Reproducir sonido' });
    expect(sound).toBeChecked();
    await user.click(sound);
    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'Reproducir sonido' })).not.toBeChecked();
    });
    await user.click(screen.getByRole('checkbox', { name: 'Mostrar notificaciones del sistema' }));

    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'Reproducir sonido' })).toBeDisabled();
    });
    expect(updates[0]).toEqual({
      patch: {
        notifications: {
          enabled: true,
          reviewRequested: true,
          changesRequested: true,
          closed: true,
          sound: false,
        },
      },
    });
  });
});
