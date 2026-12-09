//! Errores que los comandos devuelven al frontend.

use serde::ser::{Serialize, SerializeStruct, Serializer};

/// Error de la app.
///
/// Se serializa como `{ "code": "...", "message": "..." }`. El `code` es estable para
/// que la interfaz decida qué mostrar; el `message` es para el usuario y **nunca debe
/// incluir secretos** (tokens, cabeceras HTTP).
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Falla de la API de ventanas de Tauri (posición, capa, visibilidad).
    #[error("error de ventana: {0}")]
    Window(#[from] tauri::Error),
    /// No existe la ventana esperada (configuración inconsistente).
    #[error("no se encontró la ventana '{0}'")]
    WindowNotFound(&'static str),
}

impl AppError {
    /// Código estable del error, para el frontend.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Window(_) => "window",
            Self::WindowNotFound(_) => "window_not_found",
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
}
