import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';

afterEach(() => {
  cleanup();
});

// jsdom no implementa showModal/close de <dialog>: polyfill mínimo para los tests.
if (typeof HTMLDialogElement !== 'undefined') {
  if (typeof HTMLDialogElement.prototype.showModal !== 'function') {
    HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) {
      this.open = true;
    };
  }
  if (typeof HTMLDialogElement.prototype.close !== 'function') {
    HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) {
      if (!this.open) {
        return;
      }
      this.open = false;
      this.dispatchEvent(new Event('close'));
    };
  }
}

// mockIPC de Tauri necesita crypto.getRandomValues.
if (typeof window.crypto?.getRandomValues !== 'function') {
  Object.defineProperty(window, 'crypto', { value: globalThis.crypto, configurable: true });
}
