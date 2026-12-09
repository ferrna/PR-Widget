fn main() {
    // Cada comando de la app necesita un permiso explícito (`allow-<comando>`) en una
    // capability: así cada ventana solo puede invocar lo que se le concede.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "get_layer_mode",
            "set_layer_mode",
            "get_snapshot",
            "refresh_now",
            "set_collapsed",
            "remove_pr",
            "open_pr",
            "open_settings",
            "get_compact",
            "set_compact",
            "report_content_height",
            "get_settings",
            "update_settings",
            "get_account",
            "set_token_expiry",
            "save_credentials",
            "clear_credentials",
            "list_workspaces",
            "search_repositories",
            "get_autostart",
            "set_autostart",
        ]),
    ))
    .expect("falló tauri_build");
}
