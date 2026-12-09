import { useEffect, useState } from 'react';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { errorMessage, getLayerMode, setLayerMode } from '../../ipc/commands';
import type { LayerMode } from '../../ipc/types';
import { SnapshotPanel } from './SnapshotPanel';

const LAYER_OPTIONS: ReadonlyArray<{ mode: LayerMode; label: string }> = [
  { mode: 'bottom', label: 'Fondo (detrás de las ventanas)' },
  { mode: 'top', label: 'Siempre encima' },
];

/**
 * Vista provisoria: el snapshot real (Hito 4) y los controles del Hito 1 para validar la
 * ventana (capa y modal). Las tarjetas de PRs reemplazan este contenido en el Hito 6 y
 * el selector de capa se muda a la ventana de configuración en el Hito 7.
 */
export function WidgetApp() {
  const [layer, setLayer] = useState<LayerMode | null>(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [lastAction, setLastAction] = useState<string | null>(null);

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

      <section className="panel" aria-labelledby="dialog-test-title">
        <h2 id="dialog-test-title" className="panel__title">
          Prueba del modal
        </h2>
        <button type="button" className="button" onClick={() => setDialogOpen(true)}>
          Abrir modal de prueba
        </button>
        {/* Siempre montado: los lectores de pantalla solo anuncian cambios en regiones vivas ya presentes. */}
        <p className="panel__hint" aria-live="polite">
          {lastAction && `Última acción: ${lastAction}`}
        </p>
      </section>

      <ConfirmDialog
        open={dialogOpen}
        title="¿Quitar este PR del escritorio?"
        description="Es solo una prueba: no se quita nada."
        confirmLabel="Quitar"
        onConfirm={() => {
          setDialogOpen(false);
          setLastAction('confirmado');
        }}
        onCancel={() => {
          setDialogOpen(false);
          setLastAction('cancelado');
        }}
      />
    </main>
  );
}
