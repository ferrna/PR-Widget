import { useState } from 'react';
import type { NotificationPrefs } from '../../ipc/bindings/NotificationPrefs';
import { errorMessage, updateSettings } from '../../ipc/commands';
import type { SettingsSectionProps } from './types';

const NOTIFICATION_KINDS: ReadonlyArray<{
  key: Exclude<keyof NotificationPrefs, 'enabled' | 'sound'>;
  label: string;
}> = [
  { key: 'reviewRequested', label: 'Me piden revisar un PR' },
  { key: 'changesRequested', label: 'Piden cambios en un PR mío' },
  { key: 'closed', label: 'Un PR mío se mergeó o se rechazó' },
];

/** Notificaciones del sistema: interruptor general, tipos y sonido. */
export function NotificationsSection({ settings, onSettingsChange }: SettingsSectionProps) {
  // Mientras se guarda no se puede cambiar otra cosa: el cambio siguiente se calcularía
  // sobre las preferencias viejas y pisaría al anterior.
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const prefs = settings.notifications;

  async function change(next: NotificationPrefs) {
    setError(null);
    setSaving(true);
    try {
      onSettingsChange(await updateSettings({ notifications: next }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudieron guardar las notificaciones.'));
    } finally {
      setSaving(false);
    }
  }

  return (
    <section className="panel" aria-labelledby="notifications-title">
      <h2 id="notifications-title" className="panel__title">
        Notificaciones
      </h2>
      <div className="checklist-group">
        <label className="checklist__option">
          <input
            type="checkbox"
            checked={prefs.enabled}
            disabled={saving}
            onChange={(event) => void change({ ...prefs, enabled: event.target.checked })}
          />
          Mostrar notificaciones del sistema
        </label>
        <ul className="checklist" aria-label="Tipos de notificación">
          {NOTIFICATION_KINDS.map(({ key, label }) => (
            <li key={key}>
              <label className="checklist__option">
                <input
                  type="checkbox"
                  checked={prefs[key]}
                  disabled={saving || !prefs.enabled}
                  onChange={(event) => void change({ ...prefs, [key]: event.target.checked })}
                />
                {label}
              </label>
            </li>
          ))}
        </ul>
        <label className="checklist__option">
          <input
            type="checkbox"
            checked={prefs.sound}
            disabled={saving || !prefs.enabled}
            onChange={(event) => void change({ ...prefs, sound: event.target.checked })}
          />
          Reproducir sonido
        </label>
      </div>
      <p className="panel__hint">
        No se avisa lo que ya estaba al abrir la app. El sonido suena una vez por actualización (en
        Windows, el de "Detención crítica"). Windows y macOS pueden silenciarlas (No molestar /
        Concentración).
      </p>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}
