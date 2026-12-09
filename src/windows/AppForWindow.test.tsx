import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { settingsView } from '../test/fixtures';
import { AppForWindow } from './AppForWindow';

// Desmontar antes de limpiar los mocks: al desmontar se deja de escuchar eventos, y eso
// usa el mock que `clearMocks` borra.
afterEach(() => {
  cleanup();
  clearMocks();
});

describe('AppForWindow', () => {
  it('la ventana settings muestra la configuración', async () => {
    mockIPC(
      (cmd) => {
        if (cmd === 'get_account')
          return { configured: false, displayName: null, tokenExpiresOn: null };
        if (cmd === 'get_settings') return settingsView();
        return null;
      },
      { shouldMockEvents: true },
    );

    render(<AppForWindow label="settings" />);

    expect(
      await screen.findByRole('heading', { name: 'Configuración (provisoria)' }),
    ).toBeInTheDocument();
  });

  it('cualquier otra ventana muestra el widget', () => {
    mockIPC(() => null, { shouldMockEvents: true });

    render(<AppForWindow label="widget" />);

    expect(screen.getByRole('heading', { name: 'PR Widget' })).toBeInTheDocument();
  });
});
