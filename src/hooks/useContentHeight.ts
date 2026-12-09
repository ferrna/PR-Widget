import { useEffect, type RefObject } from 'react';
import { reportContentHeight } from '../ipc/commands';

/** Espera máxima a que la ventana termine de agrandarse antes de volver a mostrar el scroll. */
const GROW_TIMEOUT_MS = 300;

/**
 * Informa a Rust el alto del contenido de `ref` (más `extra`, el padding de afuera) cada
 * vez que cambia, para que la ventana tenga ese alto y su parte transparente no tape el
 * escritorio. `minHeight` reserva lugar (por ejemplo, para un diálogo abierto).
 *
 * El padre de `ref` es el contenedor con scroll. Cuando el contenido crece más que la
 * ventana (expandir una tarjeta), su scroll se oculta (`data-resizing`) hasta que la
 * ventana se agranda: si no, la barra aparece un instante. Si al final no entra en la
 * pantalla, la barra vuelve, que es lo correcto.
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
    const container = element.parentElement;
    let last = -1;
    let growing = 0;
    let disposed = false;
    const timers = new Set<ReturnType<typeof setTimeout>>();

    // Vuelve a mostrar el scroll cuando la ventana termina de crecer (evento `resize`) o,
    // si no llega (ya tenía ese alto, o quedó recortada), tras un tiempo máximo.
    const settle = () => {
      let done = false;
      const finish = () => {
        if (done) return;
        done = true;
        window.removeEventListener('resize', finish);
        clearTimeout(timer);
        timers.delete(timer);
        growing -= 1;
        if (growing === 0 && !disposed) {
          delete container?.dataset.resizing;
        }
      };
      const timer = setTimeout(finish, GROW_TIMEOUT_MS);
      timers.add(timer);
      window.addEventListener('resize', finish);
    };

    // Se llama después del layout y antes de pintar: ocultar el scroll acá evita que se vea.
    const report = () => {
      const height = Math.ceil(Math.max(element.getBoundingClientRect().height + extra, minHeight));
      if (height === last) {
        return;
      }
      last = height;
      const grows = container !== null && height > window.innerHeight;
      if (grows) {
        growing += 1;
        container.dataset.resizing = '';
      }
      reportContentHeight(height)
        .catch(() => {
          // Sin ajuste, la ventana queda con el alto anterior: no es un error para mostrar.
          last = -1;
        })
        .finally(() => {
          if (grows) settle();
        });
    };
    const observer = new ResizeObserver(report);
    observer.observe(element);
    report();
    return () => {
      disposed = true;
      observer.disconnect();
      timers.forEach(clearTimeout);
      delete container?.dataset.resizing;
    };
  }, [ref, extra, minHeight]);
}
