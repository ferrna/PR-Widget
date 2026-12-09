import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, waitFor } from '@testing-library/react';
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
  return <div ref={ref} />;
}

describe('useContentHeight', () => {
  it('informa el alto del contenido más el padding, o el mínimo pedido', async () => {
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
});
