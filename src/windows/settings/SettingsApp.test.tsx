import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { SETTINGS_EVENT } from '../../ipc/events';
import { NO_ACCOUNT, account, settingsView } from '../../test/fixtures';
import { SettingsApp } from './SettingsApp';

// Desmontar antes de limpiar los mocks: al desmontar se deja de escuchar eventos, y eso
// usa el mock que `clearMocks` borra.
afterEach(() => {
  cleanup();
  clearMocks();
});

function mockBackend(configured: boolean) {
  mockIPC(
    (cmd) => {
      if (cmd === 'get_account') return configured ? account() : NO_ACCOUNT;
      if (cmd === 'get_settings') return settingsView();
      if (cmd === 'list_workspaces') return [];
      if (cmd === 'get_autostart') return false;
      return null;
    },
    { shouldMockEvents: true },
  );
}

describe('SettingsApp', () => {
  it('sin token muestra todo menos los repositorios', async () => {
    mockBackend(false);
    render(<SettingsApp />);

    expect(screen.getByRole('heading', { level: 1, name: 'Configuración' })).toBeInTheDocument();
    expect(await screen.findByRole('heading', { name: 'General' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Notificaciones' })).toBeInTheDocument();
    expect(screen.getByText('Sin token configurado.')).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: /Repositorios/ })).not.toBeInTheDocument();
  });

  it('con token muestra los repositorios y se actualiza con el evento', async () => {
    mockBackend(true);
    render(<SettingsApp />);
    expect(await screen.findByText('≈ 30 consultas por hora')).toBeInTheDocument();

    await emit(
      SETTINGS_EVENT,
      settingsView({
        quota: {
          requestsPerHour: 720,
          workspaces: 2,
          workspacesKnown: true,
          repos: 10,
          level: 'high',
          warnAbove: 600,
          hourlyLimit: 1000,
        },
      }),
    );

    expect(await screen.findByText('≈ 720 consultas por hora')).toBeInTheDocument();
  });
});
