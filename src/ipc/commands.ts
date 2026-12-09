import { invoke } from '@tauri-apps/api/core';
import type { AccountInfo } from './bindings/AccountInfo';
import type { RepoSearchPage } from './bindings/RepoSearchPage';
import type { SavedCredentials } from './bindings/SavedCredentials';
import type { SettingsPatch } from './bindings/SettingsPatch';
import type { SettingsView } from './bindings/SettingsView';
import type { Snapshot } from './bindings/Snapshot';
import type { WorkspaceOption } from './bindings/WorkspaceOption';
import type { AppError, LayerMode } from './types';

/** Devuelve la capa actual de la ventana del widget. */
export function getLayerMode(): Promise<LayerMode> {
  return invoke<LayerMode>('get_layer_mode');
}

/** Cambia la capa de la ventana del widget (fondo o siempre encima). */
export function setLayerMode(mode: LayerMode): Promise<void> {
  return invoke<void>('set_layer_mode', { mode });
}

/** Si el widget está compacto (solo el logo y los contadores). */
export function getCompact(): Promise<boolean> {
  return invoke<boolean>('get_compact');
}

/** Compacta o expande el widget (se recuerda entre reinicios). */
export function setCompact(compact: boolean): Promise<void> {
  return invoke<void>('set_compact', { compact });
}

/** Informa el alto del contenido (px CSS) para ajustar la ventana. */
export function reportContentHeight(height: number): Promise<void> {
  return invoke<void>('report_content_height', { height });
}

/** Snapshot actual: tarjetas y estado de la sincronización. */
export function getSnapshot(): Promise<Snapshot> {
  return invoke<Snapshot>('get_snapshot');
}

/** Pide sincronizar ya. */
export function refreshNow(): Promise<void> {
  return invoke<void>('refresh_now');
}

/** Colapsa o expande una tarjeta. */
export function setCollapsed(key: string, collapsed: boolean): Promise<void> {
  return invoke<void>('set_collapsed', { key, collapsed });
}

/** Quita una tarjeta (la confirmación es de la interfaz). */
export function removePr(key: string): Promise<void> {
  return invoke<void>('remove_pr', { key });
}

/** Abre el PR en el navegador (Rust usa la URL que tiene guardada). */
export function openPr(key: string): Promise<void> {
  return invoke<void>('open_pr', { key });
}

/** Abre la ventana de configuración. */
export function openSettings(): Promise<void> {
  return invoke<void>('open_settings');
}

/** Configuración no secreta. */
export function getSettings(): Promise<SettingsView> {
  return invoke<SettingsView>('get_settings');
}

/** Cambia el intervalo, los repositorios seguidos o las notificaciones. */
export function updateSettings(patch: SettingsPatch): Promise<SettingsView> {
  return invoke<SettingsView>('update_settings', { patch });
}

/** Cuenta configurada (nunca el token). */
export function getAccount(): Promise<AccountInfo> {
  return invoke<AccountInfo>('get_account');
}

/**
 * Valida el token contra Bitbucket y lo guarda en el llavero del sistema.
 * `expiresOn` es una fecha `YYYY-MM-DD` o `null`. Devuelve la cuenta y los scopes de
 * escritura que tenga de más.
 */
export function saveCredentials(
  token: string,
  expiresOn: string | null,
): Promise<SavedCredentials> {
  return invoke<SavedCredentials>('save_credentials', { token, expiresOn });
}

/** Cambia el vencimiento del token guardado (`YYYY-MM-DD`, o `null` para quitarlo). */
export function setTokenExpiry(expiresOn: string | null): Promise<AccountInfo> {
  return invoke<AccountInfo>('set_token_expiry', { expiresOn });
}

/** Borra el token, la cuenta y las tarjetas. */
export function clearCredentials(): Promise<void> {
  return invoke<void>('clear_credentials');
}

/** Workspaces del usuario. */
export function listWorkspaces(): Promise<WorkspaceOption[]> {
  return invoke<WorkspaceOption[]>('list_workspaces');
}

/** Busca repositorios de un workspace por nombre (`page` desde 1). */
export function searchRepositories(
  workspace: string,
  query: string,
  page: number,
): Promise<RepoSearchPage> {
  return invoke<RepoSearchPage>('search_repositories', { workspace, query, page });
}

/** Si la app se inicia con el sistema (lo informa el sistema). */
export function getAutostart(): Promise<boolean> {
  return invoke<boolean>('get_autostart');
}

/** Activa o desactiva el inicio con el sistema; devuelve el estado resultante. */
export function setAutostart(enabled: boolean): Promise<boolean> {
  return invoke<boolean>('set_autostart', { enabled });
}

/** Convierte cualquier error de `invoke` en un mensaje para el usuario. */
export function errorMessage(error: unknown, fallback: string): string {
  if (isAppError(error)) {
    return error.message;
  }
  return fallback;
}

function isAppError(error: unknown): error is AppError {
  return (
    typeof error === 'object' &&
    error !== null &&
    'message' in error &&
    typeof error.message === 'string' &&
    'code' in error &&
    typeof error.code === 'string'
  );
}
