import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it } from 'vitest';
import {
  errorMessage,
  getLayerMode,
  saveCredentials,
  searchRepositories,
  setCollapsed,
  setLayerMode,
  updateSettings,
} from './commands';

afterEach(() => {
  clearMocks();
});

describe('getLayerMode', () => {
  it('devuelve la capa que informa Rust', async () => {
    mockIPC((cmd) => (cmd === 'get_layer_mode' ? 'top' : null));

    await expect(getLayerMode()).resolves.toBe('top');
  });
});

describe('setLayerMode', () => {
  it('invoca set_layer_mode con el modo indicado', async () => {
    const calls: Array<{ cmd: string; args: unknown }> = [];
    mockIPC((cmd, args) => {
      calls.push({ cmd, args });
      return null;
    });

    await setLayerMode('top');

    expect(calls).toEqual([{ cmd: 'set_layer_mode', args: { mode: 'top' } }]);
  });

  it('propaga el error que devuelve Rust', async () => {
    mockIPC(() => {
      throw { code: 'window', message: 'fallo de ventana' };
    });

    await expect(setLayerMode('bottom')).rejects.toEqual({
      code: 'window',
      message: 'fallo de ventana',
    });
  });
});

describe('comandos con argumentos', () => {
  it('envían los nombres de argumentos que espera Rust (camelCase)', async () => {
    const calls: Array<{ cmd: string; args: unknown }> = [];
    mockIPC((cmd, args) => {
      calls.push({ cmd, args });
      return null;
    });

    await setCollapsed('k#1', true);
    await updateSettings({ pollIntervalMinutes: 5 });
    await saveCredentials('token-de-prueba', null);
    await searchRepositories('acme', 'web', 1);

    expect(calls).toEqual([
      { cmd: 'set_collapsed', args: { key: 'k#1', collapsed: true } },
      { cmd: 'update_settings', args: { patch: { pollIntervalMinutes: 5 } } },
      { cmd: 'save_credentials', args: { token: 'token-de-prueba', expiresOn: null } },
      { cmd: 'search_repositories', args: { workspace: 'acme', query: 'web', page: 1 } },
    ]);
  });
});

describe('errorMessage', () => {
  it('usa el message de un AppError', () => {
    expect(errorMessage({ code: 'window', message: 'detalle' }, 'genérico')).toBe('detalle');
  });

  it('usa el texto genérico para cualquier otra cosa', () => {
    expect(errorMessage(new Error('interno'), 'genérico')).toBe('genérico');
    expect(errorMessage('texto', 'genérico')).toBe('genérico');
    expect(errorMessage(null, 'genérico')).toBe('genérico');
  });
});
