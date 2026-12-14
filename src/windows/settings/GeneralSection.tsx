import { useEffect, useId, useState } from 'react';
import { errorMessage, getAutostart, setAutostart, updateSettings } from '../../ipc/commands';
import type { SettingsSectionProps } from './types';

/** Intervalo de sincronización e inicio con el sistema. */
export function GeneralSection({ settings, onSettingsChange }: SettingsSectionProps) {
  const intervalId = useId();
  const [error, setError] = useState<string | null>(null);
  // `null` mientras se lee del sistema.
  const [autostart, setAutostartState] = useState<boolean | null>(null);
  const [autostartPending, setAutostartPending] = useState(false);
  const [autostartError, setAutostartError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    getAutostart()
      .then((enabled) => {
        if (!cancelled) {
          setAutostartState(enabled);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setAutostartError(errorMessage(err, 'No se pudo leer el inicio con el sistema.'));
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function changeInterval(minutes: number) {
    setError(null);
    try {
      onSettingsChange(await updateSettings({ pollIntervalMinutes: minutes }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar el intervalo.'));
    }
  }

  async function changeShowOnDesktop(enabled: boolean) {
    setError(null);
    try {
      onSettingsChange(await updateSettings({ showOnDesktop: enabled }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar la preferencia.'));
    }
  }

  async function changeAutostart(enabled: boolean) {
    setAutostartPending(true);
    setAutostartError(null);
    try {
      setAutostartState(await setAutostart(enabled));
    } catch (err) {
      setAutostartError(errorMessage(err, 'No se pudo cambiar el inicio con el sistema.'));
    } finally {
      setAutostartPending(false);
    }
  }

  return (
    <section className="panel" aria-labelledby="general-title">
      <h2 id="general-title" className="panel__title">
        General
      </h2>
      <div className="field">
        <label htmlFor={intervalId}>Actualizar cada</label>
        <select
          id={intervalId}
          className="field__input"
          value={settings.pollIntervalMinutes}
          onChange={(event) => void changeInterval(Number(event.target.value))}
        >
          {settings.pollIntervals.map((minutes) => (
            <option key={minutes} value={minutes}>
              {minutes} min
            </option>
          ))}
        </select>
        <span className="field__hint">
          Más seguido muestra los cambios antes y consume más cuota de la API.
        </span>
      </div>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
      <label className="checklist__option">
        <input
          type="checkbox"
          checked={settings.showOnDesktop}
          onChange={(event) => void changeShowOnDesktop(event.target.checked)}
        />
        Mostrar siempre en el escritorio
      </label>
      <p className="panel__hint">
        El widget queda fijo en el escritorio, visible al hacer Win+D. Sin esto, se puede mostrar u
        ocultar desde el ícono en la bandeja.
      </p>
      <label className="checklist__option">
        <input
          type="checkbox"
          checked={autostart ?? false}
          disabled={autostart === null || autostartPending}
          onChange={(event) => void changeAutostart(event.target.checked)}
        />
        Iniciar con el sistema
      </label>
      <p className="panel__hint">Abre el widget al iniciar sesión en la PC.</p>
      {autostartError && (
        <p role="alert" className="panel__error">
          {autostartError}
        </p>
      )}
    </section>
  );
}
