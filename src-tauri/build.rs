fn main() {
    // Cada comando de la app necesita un permiso explícito (`allow-<comando>`) en una
    // capability: así cada ventana solo puede invocar lo que se le concede.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["get_layer_mode", "set_layer_mode"]),
    ))
    .expect("falló tauri_build");
}
