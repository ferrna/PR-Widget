import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import { useRef } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useContentHeight } from './useContentHeight';

afterEach(() => {
  cleanup();
  clearMocks();
  vi.unstubAllGlobals();
});

function Probe({ minHeight }: { minHeight: number }) {
  const ref = useRef<HTMLDivElement>(null);
  useContentHeight(ref, 24, minHeight);
  return (
    <main data-testid="scroll">
      <div ref={ref} />
    </main>
  );
}

/** `ResizeObserver` falso: devuelve la función que simula un cambio de tamaño. */
function stubResizeObserver(): () => void {
  let notify: () => void = () => {};
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(callback: () => void) {
        notify = callback;
      }
      observe() {}
      disconnect() {}
    },
  );
  return () => notify();
}

describe('useContentHeight', () => {
  it('informa el alto del contenido más el padding, o el mínimo pedido', async () => {
    const notify = stubResizeObserver();
    let height = 100.4;
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(
      () => ({ height }) as DOMRect,
    );
    const reported: unknown[] = [];
    mockIPC((cmd, args) => {
      if (cmd === 'report_content_height') reported.push(args);
    });

    const { rerender } = render(<Probe minHeight={0} />);
    await waitFor(() => expect(reported).toEqual([{ height: 125 }]));

    // Mismo alto: no se vuelve a informar.
    notify();
    height = 300;
    notify();
    rerender(<Probe minHeight={400} />);

    await waitFor(() =>
      expect(reported).toEqual([{ height: 125 }, { height: 324 }, { height: 400 }]),
    );
  });

  it('oculta el scroll mientras la ventana crece y lo vuelve a mostrar', async () => {
    const notify = stubResizeObserver();
    let height = 100;
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(
      () => ({ height }) as DOMRect,
    );
    let resolveGrow: (value: unknown) => void = () => {};
    mockIPC((cmd, args) => {
      if (cmd === 'report_content_height' && (args as { height: number }).height > 500) {
        return new Promise((resolve) => {
          resolveGrow = resolve;
        });
      }
    });
    render(<Probe minHeight={0} />);
    const scroll = screen.getByTestId('scroll');
    expect(scroll).not.toHaveAttribute('data-resizing');

    // Más alto que la ventana (jsdom: 768 px): se oculta el scroll en el mismo instante.
    height = window.innerHeight + 200;
    notify();
    expect(scroll).toHaveAttribute('data-resizing');

    // Rust ajustó la ventana y llegó el `resize`.
    resolveGrow(null);
    // Deja correr la respuesta del comando: recién ahí se espera el `resize`.
    await new Promise((resolve) => setTimeout(resolve, 0));
    window.dispatchEvent(new Event('resize'));
    await waitFor(() => expect(scroll).not.toHaveAttribute('data-resizing'));
  });
});
