import { useEffect, useState } from 'react';
import type { Snapshot } from '../ipc/bindings/Snapshot';
import { errorMessage, getSnapshot } from '../ipc/commands';
import { onSnapshotUpdated } from '../ipc/events';

/**
 * Snapshot actual y sus actualizaciones. Primero se suscribe al evento y recién después
 * pide el snapshot inicial: así no se pierde ninguno. Si llega un evento antes que la
 * respuesta inicial, la respuesta (más vieja) se descarta.
 */
export function useSnapshot(): { snapshot: Snapshot | null; error: string | null } {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    let receivedEvent = false;
    let unlisten: (() => void) | undefined;

    async function subscribe() {
      try {
        const stop = await onSnapshotUpdated((next) => {
          if (!cancelled) {
            receivedEvent = true;
            setSnapshot(next);
          }
        });
        if (cancelled) {
          stop();
          return;
        }
        unlisten = stop;
        const initial = await getSnapshot();
        if (!cancelled && !receivedEvent) {
          setSnapshot(initial);
        }
      } catch (err) {
        if (!cancelled) {
          setError(errorMessage(err, 'No se pudo obtener el estado de los PRs.'));
        }
      }
    }

    void subscribe();
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  return { snapshot, error };
}
