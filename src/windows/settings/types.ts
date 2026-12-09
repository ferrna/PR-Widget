import type { SettingsView } from '../../ipc/bindings/SettingsView';

/** Props de las secciones que leen y guardan la configuración. */
export type SettingsSectionProps = {
  settings: SettingsView;
  onSettingsChange: (settings: SettingsView) => void;
};

/** Fecha local en formato `YYYY-MM-DD` (el de `<input type="date">`). */
export function isoDate(date: Date): string {
  const month = String(date.getMonth() + 1).padStart(2, '0');
  const day = String(date.getDate()).padStart(2, '0');
  return `${date.getFullYear()}-${month}-${day}`;
}

/** Hoy y dentro de un año (el vencimiento máximo de un token de Atlassian). */
export function expiryRange(today = new Date()): { min: string; max: string } {
  const max = new Date(today);
  max.setFullYear(max.getFullYear() + 1);
  return { min: isoDate(today), max: isoDate(max) };
}
