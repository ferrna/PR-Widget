/**
 * Capa de la ventana del widget.
 * - `bottom`: detrás de todas las ventanas (capa de escritorio).
 * - `top`: siempre encima.
 *
 * Debe coincidir con `LayerMode` en `src-tauri/src/window.rs` (serde `rename_all = "lowercase"`).
 * Desde el Hito 4 estos tipos se generan con ts-rs en `src/ipc/bindings/`.
 */
export type LayerMode = 'bottom' | 'top';

/** Error que devuelven los comandos de Rust (`AppError` en `src-tauri/src/error.rs`). */
export type AppError = {
  code: string;
  message: string;
};
