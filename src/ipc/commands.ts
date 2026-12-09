import { invoke } from '@tauri-apps/api/core';
import type { AppError, LayerMode } from './types';

/** Devuelve la capa actual de la ventana del widget. */
export function getLayerMode(): Promise<LayerMode> {
  return invoke<LayerMode>('get_layer_mode');
}

/** Cambia la capa de la ventana del widget (fondo o siempre encima). */
export function setLayerMode(mode: LayerMode): Promise<void> {
  return invoke<void>('set_layer_mode', { mode });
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
