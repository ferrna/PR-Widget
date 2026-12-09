//! Lectura tolerante y escritura atómica de los archivos JSON de la app
//! (`settings.json`, `tracker.json`).

use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Resultado de leer un archivo JSON de la app.
#[derive(Debug, PartialEq, Eq)]
pub enum JsonFile<T> {
    /// Se leyó y es válido.
    Loaded(T),
    /// No existe, o estaba dañado y se respaldó en `.bak`: corresponden los valores por
    /// defecto y se puede sobrescribir.
    Missing,
    /// Existe pero no se pudo leer (bloqueado, sin permisos): corresponden los valores por
    /// defecto, pero **no** hay que sobrescribirlo, porque se perderían los datos por un
    /// error que puede ser transitorio.
    Unreadable,
}

/// Lee y valida un archivo JSON. Nunca falla: si el contenido no se puede interpretar o
/// `validate` lo rechaza, lo respalda en `<archivo>.json.bak` y devuelve
/// [`JsonFile::Missing`]. `label` nombra el archivo en los mensajes ("la configuración").
pub fn read_json<T: DeserializeOwned>(
    path: &Path,
    label: &str,
    validate: impl FnOnce(&T) -> Result<(), String>,
) -> JsonFile<T> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => return JsonFile::Missing,
        Err(err) => {
            eprintln!(
                "[pr-widget] no se pudo leer {label}, se usan los valores por defecto: {err}"
            );
            return JsonFile::Unreadable;
        }
    };
    let parsed = serde_json::from_slice::<T>(&bytes)
        .map_err(|err| err.to_string())
        .and_then(|value| validate(&value).map(|()| value));
    match parsed {
        Ok(value) => JsonFile::Loaded(value),
        Err(reason) => {
            let backup = backup_path(path);
            eprintln!(
                "[pr-widget] no se pudo interpretar {label} ({reason}); se respalda en {} y se usan los valores por defecto",
                backup.display()
            );
            if let Err(err) = fs::rename(path, &backup) {
                eprintln!("[pr-widget] no se pudo respaldar {label}: {err}");
            }
            JsonFile::Missing
        }
    }
}

/// Guarda `value` como JSON de forma atómica: se escribe un archivo temporal en el mismo
/// directorio, se sincroniza con el disco y se renombra sobre el definitivo.
pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("la ruta no tiene directorio"))?;
    fs::create_dir_all(dir)?;
    let json = serde_json::to_vec_pretty(value)?;

    let temp = path.with_extension("json.tmp");
    let written = fs::File::create(&temp).and_then(|mut file| {
        file.write_all(&json)?;
        file.sync_all()
    });
    if let Err(err) = written.and_then(|()| fs::rename(&temp, path)) {
        let _ = fs::remove_file(&temp);
        return Err(err);
    }
    Ok(())
}

/// Ruta del respaldo de un archivo dañado.
pub fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
    struct Sample {
        n: u32,
    }

    fn accept(_: &Sample) -> Result<(), String> {
        Ok(())
    }

    #[test]
    fn escribe_y_lee() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("x.json");

        write_json_atomic(&path, &Sample { n: 3 }).unwrap();

        assert_eq!(
            read_json(&path, "x", accept),
            JsonFile::Loaded(Sample { n: 3 })
        );
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn inexistente_es_missing() {
        let dir = tempfile::tempdir().unwrap();

        assert_eq!(
            read_json::<Sample>(&dir.path().join("x.json"), "x", accept),
            JsonFile::Missing
        );
    }

    #[test]
    fn invalido_se_respalda() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        fs::write(&path, "{\"n\": 5}").unwrap();

        let result = read_json(&path, "x", |s: &Sample| {
            if s.n > 4 {
                Err("n muy grande".into())
            } else {
                Ok(())
            }
        });

        assert_eq!(result, JsonFile::Missing);
        assert!(!path.exists());
        assert_eq!(
            fs::read_to_string(backup_path(&path)).unwrap(),
            "{\"n\": 5}"
        );
    }

    #[test]
    fn ilegible_es_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        fs::create_dir_all(&path).unwrap();

        assert_eq!(
            read_json::<Sample>(&path, "x", accept),
            JsonFile::Unreadable
        );
        assert!(path.is_dir());
    }
}
