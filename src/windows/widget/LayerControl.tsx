import { useEffect, useState } from 'react';
import { ChevronIcon, LayerBottomIcon, LayerTopIcon } from '../../components/icons';
import { errorMessage, getLayerMode, setLayerMode } from '../../ipc/commands';
import type { LayerMode } from '../../ipc/types';

const LAYER_OPTIONS: ReadonlyArray<{
  mode: LayerMode;
  label: string;
  hint: string;
  Icon: typeof LayerBottomIcon;
}> = [
  {
    mode: 'bottom',
    label: 'Fondo (detrás de las ventanas)',
    hint: 'Queda en el escritorio; un clic lo trae al frente hasta que uses otra ventana.',
    Icon: LayerBottomIcon,
  },
  {
    mode: 'top',
    label: 'Siempre encima',
    hint: 'Queda sobre todas las ventanas.',
    Icon: LayerTopIcon,
  },
];

/**
 * Capa de la ventana. Colapsada (por defecto): dos botones de ícono y uno para ver el
 * detalle. Expandida: las opciones con su descripción.
 */
export function LayerControl() {
  const [layer, setLayer] = useState<LayerMode | null>(null);
  const [pending, setPending] = useState(false);
  const [expanded, setExpanded] = useState(false);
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

  const disabled = layer === null || pending;
  return (
    <section className="panel layer" aria-label="Capa de la ventana">
      <div className="layer__bar">
        <span className="layer__title">Capa</span>
        {!expanded && (
          <div className="layer__icons" role="group" aria-label="Capa de la ventana">
            {LAYER_OPTIONS.map(({ mode, label, Icon }) => (
              <button
                key={mode}
                type="button"
                className="icon-button"
                aria-label={label}
                aria-pressed={layer === mode}
                title={label}
                disabled={disabled}
                onClick={() => void changeLayer(mode)}
              >
                <Icon />
              </button>
            ))}
          </div>
        )}
        <button
          type="button"
          className="icon-button layer__toggle"
          aria-label={expanded ? 'Ocultar opciones de capa' : 'Ver opciones de capa'}
          aria-expanded={expanded}
          title={expanded ? 'Ocultar opciones' : 'Ver opciones'}
          onClick={() => setExpanded((value) => !value)}
        >
          <ChevronIcon open={expanded} />
        </button>
      </div>
      {expanded && (
        <fieldset className="segmented" disabled={disabled}>
          <legend className="visually-hidden">Capa de la ventana</legend>
          {LAYER_OPTIONS.map(({ mode, label, hint }) => (
            <label key={mode} className="segmented__option">
              <input
                type="radio"
                name="layer"
                value={mode}
                checked={layer === mode}
                onChange={() => void changeLayer(mode)}
              />
              <span>
                {label}
                <span className="segmented__hint">{hint}</span>
              </span>
            </label>
          ))}
        </fieldset>
      )}
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}
