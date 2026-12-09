//! Comandos IPC. Cada uno necesita su permiso `allow-<comando>` en la capability de
//! la ventana que lo usa (ver `build.rs` y `capabilities/`): el widget no puede invocar
//! los de credenciales ni los de configuración.
//!
//! Los que llaman a la red o crean ventanas son `async`: Tauri los corre fuera del hilo
//! principal.

use chrono::{NaiveDate, Utc};
use secrecy::{ExposeSecret, SecretBox};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::bitbucket::client::BitbucketClient;
use crate::credentials::{self, CredentialStore, KeyringStore};
use crate::dto::{
    AccountInfo, RepoSearchPage, SettingsPatch, SettingsView, Snapshot, WorkspaceOption,
};
use crate::error::{AppError, AppResult};
use crate::poller::{self, PollerState, SETTINGS_EVENT};
use crate::settings::{Account, Settings, SettingsState};
use crate::tracker::model::TrackerState;
use crate::tracker::store::TrackerStore;
use crate::window::{self, LayerMode, PositionSaver};

/// Devuelve la capa guardada de la ventana del widget.
#[tauri::command]
pub fn get_layer_mode(settings: State<'_, SettingsState>) -> LayerMode {
    settings.layer()
}

/// Cambia la capa de la ventana del widget. Primero se guarda en la configuración y
/// después se aplica: si guardar falla, no cambia nada; si falla la ventana, la capa
/// guardada se vuelve a aplicar cuando el widget pierde el foco.
#[tauri::command]
pub fn set_layer_mode(
    app: AppHandle,
    settings: State<'_, SettingsState>,
    mode: LayerMode,
) -> AppResult<()> {
    let updated = settings.update(|settings| settings.layer = mode)?;
    emit_settings(&app, &updated);
    let widget = window::widget_window(&app)?;
    window::apply_layer(&widget, mode)
}

/// Si el widget está compacto (solo el logo y los contadores).
#[tauri::command]
pub fn get_compact(settings: State<'_, SettingsState>) -> bool {
    settings.compact()
}

/// Compacta o expande el widget; se recuerda entre reinicios.
#[tauri::command]
pub fn set_compact(settings: State<'_, SettingsState>, compact: bool) -> AppResult<()> {
    settings.update(|settings| settings.compact = compact)?;
    Ok(())
}

/// El frontend informa el alto de su contenido (píxeles lógicos) y la ventana se ajusta:
/// así la parte transparente no tapa el escritorio.
#[tauri::command]
pub fn report_content_height(
    app: AppHandle,
    saver: State<'_, PositionSaver>,
    height: f64,
) -> AppResult<()> {
    // Se recuerda para reajustar el alto cuando el widget se mueve.
    saver.set_content_height(height);
    let widget = window::widget_window(&app)?;
    window::resize_to_content(&widget, height)
}

/// Snapshot actual (tarjetas + estado de la sincronización).
#[tauri::command]
pub fn get_snapshot(app: AppHandle) -> Snapshot {
    poller::snapshot(&app)
}

/// Pide un ciclo de sincronización ya (o apenas termine el que está en curso).
#[tauri::command]
pub fn refresh_now(poller: State<'_, PollerState>) {
    poller.wake();
}

/// Colapsa o expande una tarjeta.
#[tauri::command]
pub fn set_collapsed(
    app: AppHandle,
    store: State<'_, TrackerStore>,
    key: String,
    collapsed: bool,
) -> AppResult<()> {
    store.update(|state| state.set_collapsed(&key, collapsed))?;
    poller::emit_snapshot(&app);
    Ok(())
}

/// Quita una tarjeta (la confirmación es de la interfaz): una abierta se oculta hasta que
/// pidan cambios; una cerrada se elimina.
#[tauri::command]
pub fn remove_pr(app: AppHandle, store: State<'_, TrackerStore>, key: String) -> AppResult<()> {
    store.update(|state| state.remove(&key, Utc::now()))?;
    poller::emit_snapshot(&app);
    Ok(())
}

/// Abre el PR en el navegador. La URL es la **guardada en Rust** para esa clave (nunca
/// una que mande el frontend) y se valida antes de abrirla.
#[tauri::command]
pub fn open_pr(app: AppHandle, key: String) -> AppResult<()> {
    open_tracked_pr(&app, &key)
}

/// Abre el PR seguido con esa clave (también desde el clic en una notificación).
pub fn open_tracked_pr<R: Runtime>(app: &AppHandle<R>, key: &str) -> AppResult<()> {
    let raw = app
        .state::<TrackerStore>()
        .snapshot()
        .prs
        .get(key)
        .map(|pr| pr.url.clone())
        .ok_or_else(|| AppError::InvalidInput("la tarjeta no existe".to_owned()))?;
    let url = validate_pr_url(&raw)?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|err| AppError::Opener(err.to_string()))
}

/// Solo `https://bitbucket.org/...`, sin usuario, contraseña ni puerto. Se compara el host
/// parseado: un prefijo de texto aceptaría `https://bitbucket.org.otro.com/`.
pub fn validate_pr_url(raw: &str) -> AppResult<Url> {
    let invalid =
        || AppError::InvalidInput("la dirección del PR no es de bitbucket.org".to_owned());
    let url = Url::parse(raw).map_err(|_| invalid())?;
    let valid = url.scheme() == "https"
        && url.host_str() == Some("bitbucket.org")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    if valid { Ok(url) } else { Err(invalid()) }
}

/// Abre la ventana de configuración (o la trae al frente).
#[tauri::command]
pub async fn open_settings(app: AppHandle) -> AppResult<()> {
    window::open_settings_window(&app)
}

/// Configuración no secreta.
#[tauri::command]
pub fn get_settings(settings: State<'_, SettingsState>) -> SettingsView {
    SettingsView::from(&settings.current())
}

/// Cambia el intervalo o los repositorios seguidos. Se valida todo antes de guardar y
/// después se pide un ciclo con la configuración nueva.
#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    settings: State<'_, SettingsState>,
    poller: State<'_, PollerState>,
    patch: SettingsPatch,
) -> AppResult<SettingsView> {
    let updated = settings.update(|settings| patch.apply(settings))?;
    emit_settings(&app, &updated);
    poller.wake();
    Ok(SettingsView::from(&updated))
}

/// Cuenta configurada (nunca el token).
#[tauri::command]
pub fn get_account(settings: State<'_, SettingsState>) -> AccountInfo {
    AccountInfo::from(&settings.current())
}

/// Guarda el token: lo valida contra Bitbucket (usuario y scopes) **antes** de guardarlo
/// en el llavero. Si es de otra cuenta, vacía las tarjetas de la anterior. El token llega
/// como secreto: se borra de memoria al liberarse y no se devuelve nunca.
#[tauri::command]
pub async fn save_credentials(
    app: AppHandle,
    token: SecretBox<String>,
    expires_on: Option<NaiveDate>,
) -> AppResult<AccountInfo> {
    let token = credentials::parse_token(token.expose_secret())?;
    let user = BitbucketClient::new(&token)?.verify_token().await?;

    let settings = app.state::<SettingsState>();
    let previous = settings.current();
    let account = Account {
        uuid: user.uuid,
        display_name: user.display_name,
    };
    // Se valida antes de tocar el llavero: así un dato inválido no deja el token nuevo
    // guardado con la cuenta anterior.
    let mut candidate = previous.clone();
    candidate.account = Some(account.clone());
    candidate.token_expires_on = expires_on;
    candidate.validate()?;

    KeyringStore::new().save(&token)?;
    let poller = app.state::<PollerState>();
    // Primero se invalida el cliente: un ciclo en curso con el token anterior se descarta
    // antes de que se vacíe el tracker (ver `TrackerStore::reconcile_if`).
    poller.invalidate_client();
    let account_changed =
        previous.account.as_ref().map(|old| old.uuid.as_str()) != Some(account.uuid.as_str());
    if account_changed {
        clear_tracker(&app)?;
    }
    let updated = settings.update(|settings| {
        settings.account = Some(account);
        settings.token_expires_on = expires_on;
    })?;
    // Y otra vez después de guardar la cuenta: un ciclo que tomó el cliente nuevo pero
    // leyó la cuenta anterior también se descarta (ver `poller::sync_once`).
    poller.invalidate_client();

    emit_settings(&app, &updated);
    poller::emit_snapshot(&app);
    poller.wake();
    Ok(AccountInfo::from(&updated))
}

/// Borra el token del llavero, la cuenta y las tarjetas.
#[tauri::command]
pub fn clear_credentials(app: AppHandle) -> AppResult<()> {
    KeyringStore::new().delete()?;
    let poller = app.state::<PollerState>();
    poller.invalidate_client();
    clear_tracker(&app)?;
    let updated = app.state::<SettingsState>().update(|settings| {
        settings.account = None;
        settings.token_expires_on = None;
    })?;

    emit_settings(&app, &updated);
    poller::emit_snapshot(&app);
    poller.wake();
    Ok(())
}

/// Workspaces del usuario, para el selector de repositorios.
#[tauri::command]
pub async fn list_workspaces(app: AppHandle) -> AppResult<Vec<WorkspaceOption>> {
    let (client, _) = app.state::<PollerState>().client(&KeyringStore::new())?;
    let workspaces = client.workspaces().await?;
    Ok(workspaces.into_iter().map(WorkspaceOption::from).collect())
}

/// Busca repositorios de un workspace por nombre.
#[tauri::command]
pub async fn search_repositories(
    app: AppHandle,
    workspace: String,
    query: String,
    page: u32,
) -> AppResult<RepoSearchPage> {
    let (client, _) = app.state::<PollerState>().client(&KeyringStore::new())?;
    let result = client.search_repositories(&workspace, &query, page).await?;
    Ok(RepoSearchPage::from_api(result, &workspace))
}

fn clear_tracker<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    app.state::<TrackerStore>().update(|state| {
        *state = TrackerState::default();
        Ok(())
    })
}

fn emit_settings<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    if let Err(err) = app.emit(SETTINGS_EVENT, SettingsView::from(settings)) {
        eprintln!("[pr-widget] no se pudo emitir la configuración: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acepta_urls_de_bitbucket() {
        assert!(validate_pr_url("https://bitbucket.org/acme/web/pull-requests/7").is_ok());
    }

    #[test]
    fn rechaza_urls_que_no_son_de_bitbucket() {
        for raw in [
            "http://bitbucket.org/acme/web/pull-requests/7",
            "https://bitbucket.org.otro.com/acme",
            "https://otro.com/https://bitbucket.org/",
            "https://usuario@bitbucket.org/acme",
            "https://bitbucket.org:8443/acme",
            "javascript:alert(1)",
            "file:///C:/Windows/System32/calc.exe",
            "no es una url",
        ] {
            assert_eq!(
                validate_pr_url(raw).unwrap_err().code(),
                "invalid_input",
                "{raw}"
            );
        }
    }
}
