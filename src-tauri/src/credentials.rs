//! Token de Bitbucket en el llavero del sistema (Windows Credential Manager / macOS
//! Keychain).
//!
//! El token nunca se escribe en archivos ni en logs y nunca se envía al frontend. En
//! memoria viaja como [`SecretString`]: su `Debug` no lo muestra y se borra al liberarse.

use secrecy::{ExposeSecret, SecretString};

use crate::error::{AppError, AppResult};

/// Servicio del llavero: el identificador de la app (`tauri.conf.json`).
pub const KEYRING_SERVICE: &str = "io.github.ferrna.prwidget";
/// Cuenta dentro del servicio.
pub const KEYRING_USER: &str = "bitbucket-api-token";
/// Largo máximo aceptado. Los tokens de Atlassian rondan los 200 caracteres y el
/// Credential Manager de Windows admite secretos de hasta 2560 bytes.
const MAX_TOKEN_LEN: usize = 1024;

/// Dónde se guarda el token. La implementación real es [`KeyringStore`]; los tests usan
/// una en memoria para no tocar el llavero del sistema (en CI no siempre está disponible).
pub trait CredentialStore: Send + Sync {
    /// Token guardado, o `None` si no hay ninguno.
    fn load(&self) -> AppResult<Option<SecretString>>;
    /// Guarda el token, reemplazando el anterior.
    fn save(&self, token: &SecretString) -> AppResult<()>;
    /// Borra el token. No falla si no había ninguno.
    fn delete(&self) -> AppResult<()>;
}

/// Valida el token tal como lo pega el usuario: sin espacios alrededor, no vacío, solo
/// ASCII visible (si no, no sería una cabecera HTTP válida) y con un largo razonable.
pub fn parse_token(raw: &str) -> AppResult<SecretString> {
    let token = raw.trim();
    if token.is_empty() {
        return Err(AppError::InvalidToken("está vacío"));
    }
    if token.len() > MAX_TOKEN_LEN {
        return Err(AppError::InvalidToken("es demasiado largo"));
    }
    if !token.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(AppError::InvalidToken(
            "tiene espacios o caracteres no permitidos",
        ));
    }
    Ok(SecretString::from(token))
}

/// Token en el llavero del sistema operativo.
#[derive(Debug)]
pub struct KeyringStore {
    service: String,
    user: String,
}

impl KeyringStore {
    /// Entrada de la app en el llavero.
    pub fn new() -> Self {
        Self::with_names(KEYRING_SERVICE, KEYRING_USER)
    }

    fn with_names(service: &str, user: &str) -> Self {
        Self {
            service: service.to_owned(),
            user: user.to_owned(),
        }
    }

    fn entry(&self) -> AppResult<keyring::Entry> {
        keyring::Entry::new(&self.service, &self.user).map_err(map_keyring_error)
    }
}

impl Default for KeyringStore {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialStore for KeyringStore {
    fn load(&self) -> AppResult<Option<SecretString>> {
        match self.entry()?.get_password() {
            Ok(password) => {
                let password = SecretString::from(password);
                // Un valor guardado a mano o por otra versión se valida igual que uno nuevo.
                parse_token(password.expose_secret()).map(Some)
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(map_keyring_error(err)),
        }
    }

    fn save(&self, token: &SecretString) -> AppResult<()> {
        self.entry()?
            .set_password(token.expose_secret())
            .map_err(map_keyring_error)
    }

    fn delete(&self) -> AppResult<()> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(map_keyring_error(err)),
        }
    }
}

/// Convierte el error del llavero en uno propio **sin el payload original**: las
/// variantes `BadEncoding` y `BadDataFormat` traen los bytes del secreto y su `Debug`
/// los imprimiría.
fn map_keyring_error(err: keyring::Error) -> AppError {
    let detail = match err {
        keyring::Error::NoEntry => "no hay un token guardado".to_owned(),
        keyring::Error::NoStorageAccess(platform) => {
            format!("el llavero está bloqueado o no da acceso ({platform})")
        }
        keyring::Error::PlatformFailure(platform) => format!("falla del sistema ({platform})"),
        keyring::Error::BadEncoding(_) | keyring::Error::BadDataFormat(..) => {
            "el valor guardado está dañado".to_owned()
        }
        keyring::Error::TooLong(..) => "el valor es demasiado largo".to_owned(),
        keyring::Error::NoDefaultStore => "no hay un llavero disponible en este sistema".to_owned(),
        _ => "error desconocido del llavero".to_owned(),
    };
    AppError::Credentials(detail)
}

/// Llavero en memoria para tests.
#[cfg(test)]
#[derive(Debug, Default)]
pub struct MemoryStore(std::sync::Mutex<Option<String>>);

#[cfg(test)]
impl CredentialStore for MemoryStore {
    fn load(&self) -> AppResult<Option<SecretString>> {
        Ok(self.0.lock().unwrap().as_deref().map(SecretString::from))
    }

    fn save(&self, token: &SecretString) -> AppResult<()> {
        *self.0.lock().unwrap() = Some(token.expose_secret().to_owned());
        Ok(())
    }

    fn delete(&self) -> AppResult<()> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_token_recorta_espacios_alrededor() {
        let token = parse_token("  ATCTT3x-abc_123=  \n").unwrap();

        assert_eq!(token.expose_secret(), "ATCTT3x-abc_123=");
    }

    #[test]
    fn parse_token_rechaza_vacio_espacios_internos_y_no_ascii() {
        for raw in ["", "   ", "abc def", "abc\tdef", "tokén", "abc\u{0}"] {
            let err = parse_token(raw).unwrap_err();
            assert_eq!(err.code(), "invalid_token", "entrada: {raw:?}");
        }
    }

    #[test]
    fn parse_token_rechaza_tokens_demasiado_largos() {
        assert!(parse_token(&"a".repeat(MAX_TOKEN_LEN)).is_ok());
        assert!(parse_token(&"a".repeat(MAX_TOKEN_LEN + 1)).is_err());
    }

    #[test]
    fn el_debug_del_token_no_lo_muestra() {
        let token = parse_token("secreto-123").unwrap();

        assert!(!format!("{token:?}").contains("secreto-123"));
    }

    #[test]
    fn los_errores_del_llavero_no_incluyen_el_secreto() {
        let err = map_keyring_error(keyring::Error::BadEncoding(b"secreto-123".to_vec()));

        assert_eq!(err.code(), "credentials");
        assert!(!err.to_string().contains("secreto-123"));
        assert!(!format!("{err:?}").contains("secreto-123"));
        assert!(!format!("{err:?}").contains("115, 101, 99")); // bytes de "sec"
    }

    #[test]
    fn memory_store_guarda_lee_y_borra() {
        let store = MemoryStore::default();
        assert!(store.load().unwrap().is_none());

        store.save(&parse_token("abc").unwrap()).unwrap();
        assert_eq!(store.load().unwrap().unwrap().expose_secret(), "abc");

        store.delete().unwrap();
        store.delete().unwrap();
        assert!(store.load().unwrap().is_none());
    }

    /// Toca el llavero real del sistema: se corre a mano con
    /// `cargo test -- --ignored keyring_real`.
    #[test]
    #[ignore = "usa el llavero real del sistema"]
    fn keyring_real_guarda_lee_y_borra() {
        let store = KeyringStore::with_names("io.github.ferrna.prwidget.test", KEYRING_USER);
        store.delete().unwrap();
        assert!(store.load().unwrap().is_none());

        store
            .save(&parse_token("valor-de-prueba").unwrap())
            .unwrap();
        assert_eq!(
            store.load().unwrap().unwrap().expose_secret(),
            "valor-de-prueba"
        );

        store.delete().unwrap();
        store.delete().unwrap();
        assert!(store.load().unwrap().is_none());
    }
}
