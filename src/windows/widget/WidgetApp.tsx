import { useEffect, useState } from 'react';
import { errorMessage, getLayerMode, setLayerMode } from '../../ipc/commands';
import type { LayerMode } from '../../ipc/types';
import { SnapshotPanel } from './SnapshotPanel';

const LAYER_OPTIONS: ReadonlyArray<{ mode: LayerMode; label: string }> = [
  { mode: 'bottom', label: 'Fondo (detrás de las ventanas)' },
  { mode: 'top', label: 'Siempre encima' },
];

/**
 * Vista provisoria: el snapshot real (Hito 4) y el selector de capa del Hito 1. Las
 * tarjetas de PRs reemplazan este contenido en el Hito 6 y el selector de capa se muda a
 * la ventana de configuración en el Hito 7.
 */
export function WidgetApp() {
  const [layer, setLayer] = useState<LayerMode | null>(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    getLayerMode()
      .then((mode) => {
        if (!cancelled) {
          setLayer(mode);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(errorMessage(err, 'No se pudo leer la capa de la ventana.'));
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function changeLayer(next: LayerMode) {
    if (next === layer || pending) {
      return;
    }
    setPending(true);
    setError(null);
    try {
      await setLayerMode(next);
      setLayer(next);
    } catch (err) {
      setError(errorMessage(err, 'No se pudo cambiar la capa de la ventana.'));
    } finally {
      setPending(false);
    }
  }

  return (
    <main className="widget">
      <header className="widget__header">
        <h1 className="widget__title">PR Widget</h1>
      </header>

      <SnapshotPanel />

      <section className="panel" aria-labelledby="layer-title">
        <h2 id="layer-title" className="panel__title">
          Capa de la ventana
        </h2>
        <fieldset className="segmented" disabled={layer === null || pending}>
          <legend className="visually-hidden">Capa de la ventana</legend>
          {LAYER_OPTIONS.map(({ mode, label }) => (
            <label key={mode} className="segmented__option">
              <input
                type="radio"
                name="layer"
                value={mode}
                checked={layer === mode}
                onChange={() => void changeLayer(mode)}
              />
              {label}
            </label>
          ))}
        </fieldset>
        {error && (
          <p role="alert" className="panel__error">
            {error}
          </p>
        )}
      </section>
    </main>
  );
}
