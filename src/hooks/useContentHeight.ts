import { useEffect, type RefObject } from 'react';
import { reportContentHeight } from '../ipc/commands';

/**
 * Informa a Rust el alto del contenido de `ref` (más `extra`, el padding de afuera) cada
 * vez que cambia, para que la ventana tenga ese alto y su parte transparente no tape el
 * escritorio. `minHeight` reserva lugar (por ejemplo, para un diálogo abierto).
 *
 * Sin `ResizeObserver` (tests en jsdom) no hace nada.
 */
export function useContentHeight(
  ref: RefObject<HTMLElement | null>,
  extra: number,
  minHeight = 0,
): void {
  useEffect(() => {
    const element = ref.current;
    if (!element || typeof ResizeObserver === 'undefined') {
      return;
    }
    let last = -1;
    const report = () => {
      const height = Math.ceil(Math.max(element.getBoundingClientRect().height + extra, minHeight));
      if (height !== last) {
        last = height;
        reportContentHeight(height).catch(() => {
          // Sin ajuste, la ventana queda con el alto anterior: no es un error para mostrar.
          last = -1;
        });
      }
    };
    const observer = new ResizeObserver(report);
    observer.observe(element);
    report();
    return () => observer.disconnect();
  }, [ref, extra, minHeight]);
}
