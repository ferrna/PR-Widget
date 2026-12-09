import { SettingsApp } from './settings/SettingsApp';
import { WidgetApp } from './widget/WidgetApp';

/** Label de la ventana de configuración (`SETTINGS_LABEL` en `src-tauri/src/window.rs`). */
export const SETTINGS_LABEL = 'settings';

/** Elige la app según la ventana: las dos comparten `index.html`. */
export function AppForWindow({ label }: { label: string }) {
  return label === SETTINGS_LABEL ? <SettingsApp /> : <WidgetApp />;
}
