import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
import { settingsView } from '../../test/fixtures';
import { SettingsApp } from './SettingsApp';

// Desmontar antes de limpiar los mocks: al desmontar se deja de escuchar eventos, y eso
// usa el mock que `clearMocks` borra.
afterEach(() => {
  cleanup();
  clearMocks();
});

const CONFIGURED = { configured: true, displayName: 'Ana Pérez', tokenExpiresOn: null };
const UNCONFIGURED = { configured: false, displayName: null, tokenExpiresOn: null };
const REPO = {
  uuid: '{00000000-0000-4000-8000-0000000000a1}',
  workspace: 'acme',
  slug: 'web',
  name: 'Web',
  fullName: 'acme/web',
};

describe('SettingsApp (provisoria)', () => {
  it('guarda el token y lo borra del campo', async () => {
    const user = userEvent.setup();
    const calls: Array<{ cmd: string; args: unknown }> = [];
    mockIPC(
      (cmd, args) => {
        calls.push({ cmd, args });
        if (cmd === 'get_account') return UNCONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'save_credentials') return CONFIGURED;
        if (cmd === 'list_workspaces') return [];
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);
    const input = await screen.findByLabelText('API token (scopes de solo lectura)');

    await user.type(input, 'token-de-prueba');
    await user.click(screen.getByRole('button', { name: 'Guardar token' }));

    expect(await screen.findByText('Token guardado para Ana Pérez.')).toBeInTheDocument();
    expect(input).toHaveValue('');
    expect(calls).toContainEqual({
      cmd: 'save_credentials',
      args: { token: 'token-de-prueba', expiresOn: null },
    });
  });

  it('muestra el error si Bitbucket rechaza el token', async () => {
    const user = userEvent.setup();
    mockIPC(
      (cmd) => {
        if (cmd === 'get_account') return UNCONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'save_credentials') {
          throw { code: 'missing_scopes', message: 'al token le faltan permisos' };
        }
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);

    await user.type(await screen.findByLabelText('API token (scopes de solo lectura)'), 'x');
    await user.click(screen.getByRole('button', { name: 'Guardar token' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('al token le faltan permisos');
  });

  it('busca repositorios y sigue uno', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockIPC(
      (cmd, args) => {
        if (cmd === 'get_account') return CONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'list_workspaces') return [{ uuid: '{w}', slug: 'acme' }];
        if (cmd === 'search_repositories') {
          return { values: [REPO], page: 1, hasNext: false, size: 1 };
        }
        if (cmd === 'update_settings') {
          updates.push(args);
          return settingsView({ watchedRepos: [{ ...REPO }] });
        }
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);
    await screen.findByRole('option', { name: 'acme' });

    await user.click(screen.getByRole('button', { name: 'Buscar' }));
    await user.click(await screen.findByRole('checkbox', { name: 'acme/web' }));

    expect(updates).toEqual([
      {
        patch: {
          watchedRepos: [{ workspace: 'acme', slug: 'web', uuid: REPO.uuid, fullName: 'acme/web' }],
        },
      },
    ]);
    expect(await screen.findByRole('checkbox', { name: 'acme/web' })).toBeChecked();
  });

  it('no deja cambiar la lista de repos mientras se guarda', async () => {
    const user = userEvent.setup();
    let resolveUpdate: (value: unknown) => void = () => {};
    mockIPC(
      (cmd) => {
        if (cmd === 'get_account') return CONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'list_workspaces') return [{ uuid: '{w}', slug: 'acme' }];
        if (cmd === 'search_repositories') {
          return { values: [REPO], page: 1, hasNext: false, size: 1 };
        }
        if (cmd === 'update_settings') {
          return new Promise((resolve) => {
            resolveUpdate = resolve;
          });
        }
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);
    await screen.findByRole('option', { name: 'acme' });
    await user.click(screen.getByRole('button', { name: 'Buscar' }));

    await user.click(await screen.findByRole('checkbox', { name: 'acme/web' }));

    expect(screen.getByRole('checkbox', { name: 'acme/web' })).toBeDisabled();
    resolveUpdate(settingsView({ watchedRepos: [{ ...REPO }] }));
    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'acme/web' })).toBeEnabled();
    });
  });

  it('guarda las preferencias de notificaciones y apaga los tipos con el general', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockIPC(
      (cmd, args) => {
        if (cmd === 'get_account') return UNCONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'update_settings') {
          updates.push(args);
          const patch = (args as { patch: { notifications: SettingsView['notifications'] } }).patch;
          return settingsView({ notifications: patch.notifications });
        }
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);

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

  it('indica los 4 permisos que necesita el token', async () => {
    mockIPC(
      (cmd) => {
        if (cmd === 'get_account') return UNCONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);

    const input = await screen.findByLabelText('API token (scopes de solo lectura)');
    const hint = document.getElementById(input.getAttribute('aria-describedby') ?? '');
    expect(hint).not.toBeNull();
    const scopes = Array.from(hint?.querySelectorAll('code') ?? [], (code) => code.textContent);
    expect(scopes).toEqual([
      'read:user:bitbucket',
      'read:workspace:bitbucket',
      'read:repository:bitbucket',
      'read:pullrequest:bitbucket',
    ]);
  });

  it('silencia el sonido y lo deshabilita con el general apagado', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockIPC(
      (cmd, args) => {
        if (cmd === 'get_account') return UNCONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'update_settings') {
          updates.push(args);
          const patch = (args as { patch: { notifications: SettingsView['notifications'] } }).patch;
          return settingsView({ notifications: patch.notifications });
        }
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);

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
