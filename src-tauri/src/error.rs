//! Errores que los comandos devuelven al frontend.

use serde::ser::{Serialize, SerializeStruct, Serializer};

/// Error de la app.
///
/// Se serializa como `{ "code": "...", "message": "..." }`. El `code` es estable para
/// que la interfaz y el poller decidan qué hacer; el `message` es para el usuario y
/// **nunca debe incluir secretos** (tokens, cabeceras HTTP).
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Falla de la API de ventanas de Tauri (posición, capa, visibilidad).
    #[error("error de ventana: {0}")]
    Window(#[from] tauri::Error),
    /// No existe la ventana esperada (configuración inconsistente).
    #[error("no se encontró la ventana '{0}'")]
    WindowNotFound(&'static str),

    /// El token no tiene un formato válido (vacío, con espacios, demasiado largo).
    #[error("el token no es válido: {0}")]
    InvalidToken(&'static str),
    /// Falla del llavero del sistema. El detalle nunca incluye el secreto.
    #[error("no se pudo acceder al llavero del sistema: {0}")]
    Credentials(String),

    /// No se pudo leer o escribir `settings.json`.
    #[error("no se pudo guardar la configuración: {0}")]
    SettingsIo(String),
    /// No hay token o cuenta configurados.
    #[error("falta configurar el token de Bitbucket")]
    NotConfigured,
    /// No se pudo abrir el navegador.
    #[error("no se pudo abrir el navegador: {0}")]
    Opener(String),

    /// No se pudo guardar `tracker.json` (estado de las tarjetas).
    #[error("no se pudo guardar el estado de las tarjetas: {0}")]
    StateIo(String),
    /// La configuración no pasa la validación.
    #[error("configuración inválida: {0}")]
    InvalidSettings(String),
    /// Un dato de entrada no tiene el formato esperado (slug, uuid, búsqueda).
    #[error("dato inválido: {0}")]
    InvalidInput(String),

    /// 401: token inválido, vencido o revocado.
    #[error("Bitbucket rechazó el token (inválido o vencido): {0}")]
    Unauthorized(String),
    /// 403: el token no tiene acceso a ese recurso.
    #[error("sin acceso en Bitbucket: {0}")]
    Forbidden(String),
    /// 404: el recurso no existe o no es visible para el token.
    #[error("no existe en Bitbucket o no hay acceso: {0}")]
    NotFound(String),
    /// 429: se agotó la cuota de la API.
    #[error("se alcanzó el límite de la API de Bitbucket")]
    RateLimited {
        /// Segundos de espera que indicó Bitbucket (`Retry-After`), si los indicó.
        retry_after_secs: Option<u64>,
    },
    /// 400: Bitbucket rechazó la consulta (filtro o parámetro inválido).
    #[error("Bitbucket rechazó la consulta: {0}")]
    BadRequest(String),
    /// 5xx: Bitbucket no está disponible.
    #[error("Bitbucket no está disponible (HTTP {0})")]
    Server(u16),
    /// Cualquier otro status que la app no espera (incluidas las redirecciones).
    #[error("respuesta inesperada de Bitbucket (HTTP {0})")]
    UnexpectedStatus(u16),
    /// Sin conexión: DNS, TCP, TLS o proxy.
    #[error("no se pudo conectar con Bitbucket: {0}")]
    Network(String),
    /// Bitbucket no respondió a tiempo.
    #[error("Bitbucket tardó demasiado en responder")]
    Timeout,
    /// La respuesta no tiene el formato esperado o viola un límite de seguridad.
    #[error("respuesta inválida de Bitbucket: {0}")]
    InvalidResponse(String),
    /// Al token le faltan scopes obligatorios.
    #[error("al token le faltan permisos: {}", .0.join(", "))]
    MissingScopes(Vec<String>),
    /// No se pudo leer o cambiar el inicio con el sistema.
    #[error("no se pudo consultar o cambiar el inicio con el sistema: {0}")]
    Autostart(String),
}

impl AppError {
    /// Código estable del error, para el frontend y el poller.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Window(_) => "window",
            Self::NotConfigured => "not_configured",
            Self::Opener(_) => "opener",
            Self::WindowNotFound(_) => "window_not_found",
            Self::InvalidToken(_) => "invalid_token",
            Self::Credentials(_) => "credentials",
            Self::SettingsIo(_) => "settings_io",
            Self::StateIo(_) => "state_io",
            Self::InvalidSettings(_) => "invalid_settings",
            Self::InvalidInput(_) => "invalid_input",
            Self::Unauthorized(_) => "unauthorized",
            Self::Forbidden(_) => "forbidden",
            Self::NotFound(_) => "not_found",
            Self::RateLimited { .. } => "rate_limited",
            Self::BadRequest(_) => "bad_request",
            Self::Server(_) => "server_error",
            Self::UnexpectedStatus(_) => "unexpected_status",
            Self::Network(_) => "network",
            Self::Timeout => "timeout",
            Self::InvalidResponse(_) => "invalid_response",
            Self::MissingScopes(_) => "missing_scopes",
            Self::Autostart(_) => "autostart",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

/// Resultado de las operaciones de la app.
pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_serializa_con_code_y_message() {
        let json = serde_json::to_value(AppError::WindowNotFound("widget")).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "code": "window_not_found",
                "message": "no se encontró la ventana 'widget'"
            })
        );
    }

    #[test]
    fn errores_de_bitbucket_tienen_codigo_estable() {
        let json = serde_json::to_value(AppError::RateLimited {
            retry_after_secs: Some(60),
        })
        .unwrap();
        assert_eq!(json["code"], "rate_limited");

        let json = serde_json::to_value(AppError::MissingScopes(vec![
            "read:user:bitbucket".into(),
            "read:pullrequest:bitbucket".into(),
        ]))
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "code": "missing_scopes",
                "message": "al token le faltan permisos: read:user:bitbucket, read:pullrequest:bitbucket"
            })
        );
    }
}
