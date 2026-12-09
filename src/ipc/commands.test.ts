import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it } from 'vitest';
import { errorMessage, getLayerMode, setLayerMode } from './commands';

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
