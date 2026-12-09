//! Cliente de solo lectura de la API de Bitbucket Cloud.
//!
//! - [`client`]: HTTP, autenticación, límites, paginación segura, caché ETag y errores.
//! - [`endpoints`]: las consultas que usa la app (validadas contra la API real).
//! - [`models`]: el subconjunto de los modelos de la API que se deserializa.

pub mod client;
pub mod endpoints;
pub mod models;

use crate::error::{AppError, AppResult};

/// Largo máximo de un slug de workspace o de repositorio.
const MAX_SLUG_LEN: usize = 100;

/// Valida un slug de workspace o de repositorio antes de usarlo en una URL: solo
/// letras, números, `-`, `_` y `.` (no `.` ni `..` solos).
pub fn validate_slug(kind: &str, value: &str) -> AppResult<()> {
    let valid = (1..=MAX_SLUG_LEN).contains(&value.len())
        && value != "."
        && value != ".."
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
    if valid {
        Ok(())
    } else {
        Err(AppError::InvalidInput(format!("{kind} inválido")))
    }
}

/// `(workspace, slug)` a partir de un `full_name` (`"{workspace}/{slug}"`), validados para
/// usarlos en una URL.
pub fn split_full_name(full_name: &str) -> Option<(&str, &str)> {
    let (workspace, slug) = full_name.split_once('/')?;
    let valid =
        validate_slug("workspace", workspace).is_ok() && validate_slug("repositorio", slug).is_ok();
    valid.then_some((workspace, slug))
}

/// Valida un UUID de Bitbucket con llaves: `{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}`.
pub fn validate_uuid(value: &str) -> AppResult<()> {
    let valid = value.len() == 38
        && value.is_ascii()
        && value.starts_with('{')
        && value.ends_with('}')
        && value[1..37].char_indices().all(|(index, c)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        });
    if valid {
        Ok(())
    } else {
        Err(AppError::InvalidInput("uuid inválido".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acepta_slugs_validos() {
        for slug in ["acme", "mi-repo", "repo_2", "web.app", "A1"] {
            assert!(validate_slug("repositorio", slug).is_ok(), "{slug}");
        }
    }

    #[test]
    fn rechaza_slugs_peligrosos() {
        let largo = "a".repeat(MAX_SLUG_LEN + 1);
        for slug in [
            "",
            ".",
            "..",
            "a/b",
            "a b",
            "a%2Fb",
            "a?b",
            "ñandú",
            largo.as_str(),
        ] {
            let err = validate_slug("repositorio", slug).unwrap_err();
            assert_eq!(err.code(), "invalid_input", "{slug}");
        }
    }

    #[test]
    fn valida_uuids_con_llaves() {
        assert!(validate_uuid("{0a1b2c3d-0000-4000-8000-00000000abcd}").is_ok());
        for uuid in [
            "",
            "0a1b2c3d-0000-4000-8000-00000000abcd",
            "{0a1b2c3d-0000-4000-8000-00000000abcg}",
            "{0a1b2c3d00000-4000-8000-00000000abcd}",
            "{0a1b2c3d-0000-4000-8000-00000000abc\"}",
            "{0a1b2c3d-0000-4000-8000-0000000ñabc}",
        ] {
            assert!(validate_uuid(uuid).is_err(), "{uuid}");
        }
    }
}
