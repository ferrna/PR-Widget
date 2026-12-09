/**
 * Tipos del IPC que no genera ts-rs. Los demás están en `./bindings/` (generados desde
 * Rust al correr `cargo test`; no editarlos a mano).
 */
export type { LayerMode } from './bindings/LayerMode';

/** Error que devuelven los comandos de Rust (`AppError` en `src-tauri/src/error.rs`). */
export type AppError = {
  code: string;
  message: string;
};
