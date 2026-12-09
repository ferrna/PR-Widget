import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { SettingsView } from './bindings/SettingsView';
import type { Snapshot } from './bindings/Snapshot';

/** Debe coincidir con `SNAPSHOT_EVENT` en `src-tauri/src/poller.rs`. */
export const SNAPSHOT_EVENT = 'snapshot://updated';
/** Debe coincidir con `SETTINGS_EVENT` en `src-tauri/src/poller.rs`. */
export const SETTINGS_EVENT = 'settings://updated';

/** Escucha los snapshots nuevos. Devuelve la función para dejar de escuchar. */
export function onSnapshotUpdated(handler: (snapshot: Snapshot) => void): Promise<UnlistenFn> {
  return listen<Snapshot>(SNAPSHOT_EVENT, (event) => handler(event.payload));
}

/** Escucha los cambios de configuración. Devuelve la función para dejar de escuchar. */
export function onSettingsUpdated(handler: (settings: SettingsView) => void): Promise<UnlistenFn> {
  return listen<SettingsView>(SETTINGS_EVENT, (event) => handler(event.payload));
}
