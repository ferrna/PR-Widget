# Proxy de implementación: notificaciones (Hito 4b)

> Basado en: [plans/notificaciones-revision.md](./notificaciones-revision.md)
> Gaps a resolver: N1–N13 (todos).

El código se escribió y verificó en un worktree descartable: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (170 ok + 2 ignorados), `pnpm check` (28 tests). Los bloques ANTES salen de `git show HEAD:<archivo>` y se comprobó por script que aplicar cada reemplazo reproduce el archivo final.

## V1: validación del plugin (hecha)

Leído el código de `tauri-plugin-notification` 2.8.1 (`src/desktop.rs`, `src/models.rs`):

- `Notification::on_action` recibe el clic en el aviso como acción `tap`, con el `id` del aviso, en Windows y macOS.
- En Windows, el clic solo se reporta mientras el aviso está en pantalla, no desde el centro de notificaciones.
- Fuera de una instalación (`target/debug` o `target/release`), el aviso no lleva el AppUserModelID de la app: sale como PowerShell.
- En escritorio, `request_permission` y `permission_state` devuelven siempre `Granted`. Esto simplifica N9.

Queda para la prueba manual N8 confirmar el clic en el equipo real.

## Tabla de referencia rápida

| Paso | Archivo | Acción | Líneas | Descripción |
|---|---|---|---|---|
| 1 | `src-tauri/Cargo.toml` | Modificar | `[dependencies]` | Dependencia del plugin de notificaciones |
| 2 | `src-tauri/src/tracker/model.rs` | Modificar | `TrackerEvent` | Eventos con rol y `ReadyForReview` |
| 3 | `src-tauri/src/tracker/reconcile.rs` | Modificar | `upsert_open`, `apply_closed`, tests | Emitir los roles y `ReadyForReview` |
| 4 | `src-tauri/src/settings.rs` | Modificar | nuevo `NotificationPrefs`, `Settings`, test | Preferencias de notificaciones |
| 5 | `src-tauri/src/dto.rs` | Modificar | `SettingsView`, `SettingsPatch`, test | Preferencias en el IPC |
| 6 | `src-tauri/src/notify.rs` | Crear | 1-553 (nuevo) | Módulo de notificaciones |
| 7 | `src-tauri/src/poller.rs` | Modificar | `PollerState`, `CycleReport`, `sync_once`, tests | Disparar las notificaciones después de cada ciclo exitoso |
| 8 | `src-tauri/src/commands.rs` | Modificar | `open_pr` | `open_tracked_pr` compartido |
| 9 | `src-tauri/src/lib.rs` | Modificar | módulos, `setup` | Registrar el plugin, el estado y el manejador del clic |
| 10 | `src/windows/settings/SettingsApp.tsx` | Modificar | imports, render, nueva sección | Sección "Notificaciones" provisoria |
| 11 | `src/test/fixtures.ts` | Modificar | `settingsView` | Fixture con preferencias |
| 12 | `src/windows/settings/SettingsApp.test.tsx` | Modificar | imports y test nuevo | Test de la sección |
| 13 | `docs/arquitectura.md` | Modificar | eventos, sección nueva, D7, árbol, plan por hitos | Arquitectura: notificaciones |
| 14 | `README.md` | Modificar | estado y "Qué hará" | README |
| 15 | `docs/pruebas-manuales.md` | Modificar | sección nueva | Pruebas manuales N1–N9 |
| 16 | `SECURITY.md` | Modificar | tabla de riesgos | Privacidad de los avisos |
| 17 | `src/ipc/bindings/*.ts` | Generar | 3 archivos (generados) | Regenerar los bindings |

## Pasos de implementación

### Paso 1: Dependencia del plugin de notificaciones

**Archivo:** `src-tauri/Cargo.toml`
**Líneas:** `[dependencies]`
**Resuelve:** N4

**Cambio 1** (líneas 39-42 del archivo actual)

**ANTES:**

```toml
# Abre los PRs en el navegador. Se usa solo desde Rust: el frontend no tiene el permiso.
tauri-plugin-opener = "2.7"

[dev-dependencies]
```

**DESPUÉS:**

```toml
# Abre los PRs en el navegador. Se usa solo desde Rust: el frontend no tiene el permiso.
tauri-plugin-opener = "2.7"
# Notificaciones del sistema, solo desde Rust (sin permisos para el frontend). Desde
# 2.8 reporta el clic en escritorio (`on_action`, acción `tap`).
tauri-plugin-notification = "2.8"

[dev-dependencies]
```


**Por qué:** V1 hecha sobre el código de `tauri-plugin-notification` 2.8.1: en escritorio reporta el clic con `on_action` (acción `tap`); en Windows solo mientras el aviso está en pantalla. `Cargo.lock` se actualiza solo (no se muestra).

### Paso 2: Eventos con rol y `ReadyForReview`

**Archivo:** `src-tauri/src/tracker/model.rs`
**Líneas:** `TrackerEvent`
**Resuelve:** N1, N7

**Cambio 1** (líneas 173-178 del archivo actual)

**ANTES:**

```rust
}

/// Evento de dominio que produce la reconciliación. Es el punto de extensión de las
/// notificaciones de la v2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
```

**DESPUÉS:**

```rust
}

/// Evento de dominio que produce la reconciliación. Alimenta las notificaciones
/// (`notify::plan`): por eso los eventos que pueden notificar llevan el rol del usuario,
/// calculado **antes** de que el PR salga del estado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
```

**Cambio 2** (líneas 186-189 del archivo actual)

**ANTES:**

```rust
        /// Repositorio.
        repo_full_name: String,
    },
    /// Cambió algo visible de una tarjeta.
```

**DESPUÉS:**

```rust
        /// Repositorio.
        repo_full_name: String,
        /// Si soy el autor.
        is_author: bool,
        /// Si soy revisor.
        is_reviewer: bool,
        /// Si es borrador (todavía no pide revisión).
        draft: bool,
        /// Última actualización (reloj de Bitbucket): distingue un PR que se acaba de
        /// asignar de uno viejo que aparece porque se empezó a seguir su repo.
        updated_on: DateTime<Utc>,
    },
    /// Un PR seguido dejó de ser borrador.
    ReadyForReview {
        /// Clave.
        key: PrKey,
        /// Título.
        title: String,
        /// Repositorio.
        repo_full_name: String,
        /// Si soy el autor.
        is_author: bool,
        /// Si soy revisor.
        is_reviewer: bool,
    },
    /// Cambió algo visible de una tarjeta.
```

**Cambio 3** (líneas 200-203 del archivo actual)

**ANTES:**

```rust
        /// Nombres de quienes pidieron cambios.
        by: Vec<String>,
    },
    /// Un PR quitado volvió porque pidieron cambios (R6).
```

**DESPUÉS:**

```rust
        /// Nombres de quienes pidieron cambios.
        by: Vec<String>,
        /// Si soy el autor.
        is_author: bool,
        /// Si soy revisor.
        is_reviewer: bool,
    },
    /// Un PR quitado volvió porque pidieron cambios (R6).
```

**Cambio 4** (líneas 209-212 del archivo actual)

**ANTES:**

```rust
        /// Nombres de quienes pidieron cambios.
        by: Vec<String>,
    },
    /// Se mergeó (la tarjeta desaparece).
```

**DESPUÉS:**

```rust
        /// Nombres de quienes pidieron cambios.
        by: Vec<String>,
        /// Si soy el autor.
        is_author: bool,
        /// Si soy revisor.
        is_reviewer: bool,
    },
    /// Se mergeó (la tarjeta desaparece).
```

**Cambio 5** (líneas 216-219 del archivo actual)

**ANTES:**

```rust
        /// Título.
        title: String,
    },
    /// Se rechazó (la tarjeta queda cerrada).
```

**DESPUÉS:**

```rust
        /// Título.
        title: String,
        /// Si era el autor.
        is_author: bool,
    },
    /// Se rechazó (la tarjeta queda cerrada).
```

**Cambio 6** (líneas 223-226 del archivo actual)

**ANTES:**

```rust
        /// Título.
        title: String,
    },
    /// Dejó de seguirse (ya no soy revisor, repo des-configurado, sin acceso, oculto y
```

**DESPUÉS:**

```rust
        /// Título.
        title: String,
        /// Si soy el autor.
        is_author: bool,
    },
    /// Dejó de seguirse (ya no soy revisor, repo des-configurado, sin acceso, oculto y
```


**Por qué:** `Added` suma `draft` y `updated_on` (filtro de N2). `Merged` y `Declined` solo llevan `is_author`: es el único rol que notifica en un cierre.

### Paso 3: Emitir los roles y `ReadyForReview`

**Archivo:** `src-tauri/src/tracker/reconcile.rs`
**Líneas:** `upsert_open`, `apply_closed`, tests
**Resuelve:** N1, N7, N12

**Cambio 1** (líneas 297-304 del archivo actual)

**ANTES:**

```rust
        events.push(TrackerEvent::Added {
            key: key.clone(),
            title: card.title.clone(),
            repo_full_name: card.repo_full_name.clone(),
        });
        next.prs.insert(key.clone(), card);
        return;
    };
```

**DESPUÉS:**

```rust
        events.push(TrackerEvent::Added {
            key: key.clone(),
            title: card.title.clone(),
            repo_full_name: card.repo_full_name.clone(),
            is_author: card.is_author,
            is_reviewer: card.is_reviewer,
            draft: card.draft,
            updated_on: card.updated_on,
        });
        next.prs.insert(key.clone(), card);
        return;
    };
```

**Cambio 2** (líneas 319-326 del archivo actual)

**ANTES:**

```rust
            events.push(TrackerEvent::Reappeared {
                key: key.clone(),
                title: card.title.clone(),
                by,
            });
        }
    } else {
        let by = names(card.participants.iter().filter(|participant| {
```

**DESPUÉS:**

```rust
            events.push(TrackerEvent::Reappeared {
                key: key.clone(),
                title: card.title.clone(),
                by,
                is_author: card.is_author,
                is_reviewer: card.is_reviewer,
            });
        }
    } else {
        let by = names(card.participants.iter().filter(|participant| {
```

**Cambio 3** (líneas 330-342 del archivo actual)

**ANTES:**

```rust
        }));
        if card != *old {
            events.push(TrackerEvent::Updated { key: key.clone() });
        }
        if !by.is_empty() {
            events.push(TrackerEvent::ChangesRequested {
                key: key.clone(),
                title: card.title.clone(),
                by,
            });
        }
    }
    next.prs.insert(key.clone(), card);
```

**DESPUÉS:**

```rust
        }));
        if card != *old {
            events.push(TrackerEvent::Updated { key: key.clone() });
        }
        if old.draft && !card.draft {
            events.push(TrackerEvent::ReadyForReview {
                key: key.clone(),
                title: card.title.clone(),
                repo_full_name: card.repo_full_name.clone(),
                is_author: card.is_author,
                is_reviewer: card.is_reviewer,
            });
        }
        if !by.is_empty() {
            events.push(TrackerEvent::ChangesRequested {
                key: key.clone(),
                title: card.title.clone(),
                by,
                is_author: card.is_author,
                is_reviewer: card.is_reviewer,
            });
        }
    }
    next.prs.insert(key.clone(), card);
```

**Cambio 4** (líneas 350-361 del archivo actual)

**ANTES:**

```rust
    pr: &PullRequest,
) {
    let closed_state = match pr.state {
        PullRequestState::Merged => {
            if next.prs.remove(key).is_some() {
                events.push(TrackerEvent::Merged {
                    key: key.clone(),
                    title: pr.title.clone(),
                });
            }
            return;
        }
```

**DESPUÉS:**

```rust
    pr: &PullRequest,
) {
    let closed_state = match pr.state {
        PullRequestState::Merged => {
            if let Some(old) = next.prs.remove(key) {
                events.push(TrackerEvent::Merged {
                    key: key.clone(),
                    title: pr.title.clone(),
                    is_author: old.is_author,
                });
            }
            return;
        }
```

**Cambio 5** (líneas 372-379 del archivo actual)

**ANTES:**

```rust
    if old.hidden.is_some() {
        remove(next, events, key);
        return;
    }
    let mut card = tracked_from_api(pr, closed_state, old.is_author, old.is_reviewer);
    card.build = old.build;
    card.collapsed = old.collapsed;
    let was_open = !old.state.is_closed();
```

**DESPUÉS:**

```rust
    if old.hidden.is_some() {
        remove(next, events, key);
        return;
    }
    let old_is_author = old.is_author;
    let mut card = tracked_from_api(pr, closed_state, old.is_author, old.is_reviewer);
    card.build = old.build;
    card.collapsed = old.collapsed;
    let was_open = !old.state.is_closed();
```

**Cambio 6** (líneas 382-389 del archivo actual)

**ANTES:**

```rust
    if was_open {
        events.push(TrackerEvent::Declined {
            key: key.clone(),
            title: pr.title.clone(),
        });
    } else if changed {
        events.push(TrackerEvent::Updated { key: key.clone() });
    }
```

**DESPUÉS:**

```rust
    if was_open {
        events.push(TrackerEvent::Declined {
            key: key.clone(),
            title: pr.title.clone(),
            is_author: old_is_author,
        });
    } else if changed {
        events.push(TrackerEvent::Updated { key: key.clone() });
    }
```

**Cambio 7** (líneas 657-665 del archivo actual)

**ANTES:**

```rust
            result.events,
            vec![TrackerEvent::Added {
                key,
                title: "PR 1".into(),
                repo_full_name: "acme/web".into()
            }]
        );
    }
```

**DESPUÉS:**

```rust
            result.events,
            vec![TrackerEvent::Added {
                key,
                title: "PR 1".into(),
                repo_full_name: "acme/web".into(),
                is_author: false,
                is_reviewer: true,
                draft: false,
                updated_on: at(0),
            }]
        );
    }
```

**Cambio 8** (líneas 778-786 del archivo actual)

**ANTES:**

```rust
            result.events,
            vec![TrackerEvent::Reappeared {
                key,
                title: "PR 1".into(),
                by: vec!["Carla Ruiz".into()]
            }]
        );
    }
```

**DESPUÉS:**

```rust
            result.events,
            vec![TrackerEvent::Reappeared {
                key,
                title: "PR 1".into(),
                by: vec!["Carla Ruiz".into()],
                is_author: false,
                is_reviewer: true,
            }]
        );
    }
```

**Cambio 9** (líneas 848-856 del archivo actual)

**ANTES:**

```rust
                TrackerEvent::Updated { key: key.clone() },
                TrackerEvent::ChangesRequested {
                    key,
                    title: "PR 1".into(),
                    by: vec!["Carla Ruiz".into()]
                }
            ]
        );
        assert!(second.events.is_empty());
```

**DESPUÉS:**

```rust
                TrackerEvent::Updated { key: key.clone() },
                TrackerEvent::ChangesRequested {
                    key,
                    title: "PR 1".into(),
                    by: vec!["Carla Ruiz".into()],
                    is_author: false,
                    is_reviewer: true,
                }
            ]
        );
        assert!(second.events.is_empty());
```

**Cambio 10** (líneas 892-904 del archivo actual)

**ANTES:**

```rust
            result.events,
            vec![
                TrackerEvent::Merged {
                    key: visible,
                    title: "PR 1".into()
                },
                TrackerEvent::Merged {
                    key: oculto,
                    title: "PR 2".into()
                },
            ]
        );
    }
```

**DESPUÉS:**

```rust
            result.events,
            vec![
                TrackerEvent::Merged {
                    key: visible,
                    title: "PR 1".into(),
                    is_author: false,
                },
                TrackerEvent::Merged {
                    key: oculto,
                    title: "PR 2".into(),
                    is_author: false,
                },
            ]
        );
    }
```

**Cambio 11** (líneas 930-938 del archivo actual)

**ANTES:**

```rust
        assert_eq!(
            result.events,
            vec![TrackerEvent::Declined {
                key: key.clone(),
                title: "PR 1".into()
            }]
        );
        assert!(pending_lookups(&result.state, &o).is_empty());
        let again = run(&result.state, &o);
```

**DESPUÉS:**

```rust
        assert_eq!(
            result.events,
            vec![TrackerEvent::Declined {
                key: key.clone(),
                title: "PR 1".into(),
                is_author: false,
            }]
        );
        assert!(pending_lookups(&result.state, &o).is_empty());
        let again = run(&result.state, &o);
```

**Cambio 12** (líneas 1204-1208 del archivo actual)

**ANTES:**

```rust
            summarize_builds(&[status(BuildState::Stopped, "a", 0)]),
            BuildSummary::Stopped
        );
    }
}
```

**DESPUÉS:**

```rust
            summarize_builds(&[status(BuildState::Stopped, "a", 0)]),
            BuildSummary::Stopped
        );
    }

    // --- Datos para las notificaciones ---

    #[test]
    fn borrador_que_pasa_a_listo_emite_ready_for_review() {
        let key = pr_key(REPO_WEB, 1);
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.draft = true;
        let state = state_with(vec![pr]);
        let mut o = obs();
        o.reviewing.push(api_pr(REPO_WEB, 1, 5));

        let result = run(&state, &o);

        assert!(result.events.contains(&TrackerEvent::ReadyForReview {
            key,
            title: "PR 1".into(),
            repo_full_name: "acme/web".into(),
            is_author: false,
            is_reviewer: true,
        }));
    }

    #[test]
    fn mergeado_lleva_el_rol_de_autor_del_estado_anterior() {
        let key = pr_key(REPO_WEB, 1);
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.is_author = true;
        pr.is_reviewer = false;
        let state = state_with(vec![pr]);

        let result = run_with_lookup(
            &state,
            &obs(),
            &key,
            LookupResult::Found(Box::new(with_state(
                api_pr(REPO_WEB, 1, 9),
                PullRequestState::Merged,
            ))),
        );

        assert_eq!(
            result.events,
            vec![TrackerEvent::Merged {
                key,
                title: "PR 1".into(),
                is_author: true,
            }]
        );
    }
}
```


**Por qué:** En `Merged` el rol sale del `TrackedPr` que devuelve `prs.remove` (antes de perderlo). Tests nuevos: borrador que pasa a listo y rol de autor en un mergeado.

### Paso 4: Preferencias de notificaciones

**Archivo:** `src-tauri/src/settings.rs`
**Líneas:** nuevo `NotificationPrefs`, `Settings`, test
**Resuelve:** N5

**Cambio 1** (líneas 58-61 del archivo actual)

**ANTES:**

```rust
}

/// Configuración de la app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
```

**DESPUÉS:**

```rust
}

/// Qué notificaciones del sistema se muestran. Todo encendido por defecto; un archivo
/// guardado antes de que existieran carga los valores por defecto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct NotificationPrefs {
    /// Interruptor general.
    pub enabled: bool,
    /// Me piden revisar (PR nuevo, listo para revisar o que reaparece).
    pub review_requested: bool,
    /// Piden cambios en un PR mío.
    pub changes_requested: bool,
    /// Un PR mío se mergeó o se rechazó.
    pub closed: bool,
}

impl Default for NotificationPrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            review_requested: true,
            changes_requested: true,
            closed: true,
        }
    }
}

/// Configuración de la app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
```

**Cambio 2** (líneas 76-79 del archivo actual)

**ANTES:**

```rust
    /// Repositorios seguidos como revisor.
    pub watched_repos: Vec<WatchedRepo>,
}
```

**DESPUÉS:**

```rust
    /// Repositorios seguidos como revisor.
    pub watched_repos: Vec<WatchedRepo>,
    /// Notificaciones del sistema.
    pub notifications: NotificationPrefs,
}
```

**Cambio 3** (líneas 88-91 del archivo actual)

**ANTES:**

```rust
            account: None,
            watched_repos: Vec::new(),
        }
    }
```

**DESPUÉS:**

```rust
            account: None,
            watched_repos: Vec::new(),
            notifications: NotificationPrefs::default(),
        }
    }
```

**Cambio 4** (líneas 239-242 del archivo actual)

**ANTES:**

```rust
        assert!(!settings.autostart);
        assert!(settings.validate().is_ok());
    }
```

**DESPUÉS:**

```rust
        assert!(!settings.autostart);
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn un_archivo_sin_preferencias_de_notificaciones_las_enciende_todas() {
        let (_dir, path) = settings_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, r#"{"version": 1, "pollIntervalMinutes": 5}"#).unwrap();

        let (settings, unreadable) = load_or_default(&path);

        assert!(!unreadable);
        assert_eq!(settings.poll_interval_minutes, 5);
        assert_eq!(settings.notifications, NotificationPrefs::default());
        assert!(settings.notifications.enabled && settings.notifications.closed);
    }
```


**Por qué:** `#[serde(default)]`: un `settings.json` anterior carga todo encendido sin cambiar `SETTINGS_VERSION` (test).

### Paso 5: Preferencias en el IPC

**Archivo:** `src-tauri/src/dto.rs`
**Líneas:** `SettingsView`, `SettingsPatch`, test
**Resuelve:** N5

**Cambio 1** (líneas 11-15 del archivo actual)

**ANTES:**

```rust
use crate::bitbucket::models::{Repository, RepositoryPage, Workspace};
use crate::bitbucket::split_full_name;
use crate::settings::{MAX_WATCHED_REPOS, POLL_INTERVALS_MINUTES, Settings, WatchedRepo};
use crate::tracker::view::PrCard;
use crate::window::LayerMode;
```

**DESPUÉS:**

```rust
use crate::bitbucket::models::{Repository, RepositoryPage, Workspace};
use crate::bitbucket::split_full_name;
use crate::settings::{
    MAX_WATCHED_REPOS, NotificationPrefs, POLL_INTERVALS_MINUTES, Settings, WatchedRepo,
};
use crate::tracker::view::PrCard;
use crate::window::LayerMode;
```

**Cambio 2** (líneas 117-120 del archivo actual)

**ANTES:**

```rust
    /// Máximo de repositorios seguidos.
    pub max_watched_repos: u32,
}
```

**DESPUÉS:**

```rust
    /// Máximo de repositorios seguidos.
    pub max_watched_repos: u32,
    /// Notificaciones del sistema.
    pub notifications: NotificationPrefs,
}
```

**Cambio 3** (líneas 127-130 del archivo actual)

**ANTES:**

```rust
            watched_repos: settings.watched_repos.clone(),
            max_watched_repos: u32::try_from(MAX_WATCHED_REPOS).unwrap_or(u32::MAX),
        }
    }
```

**DESPUÉS:**

```rust
            watched_repos: settings.watched_repos.clone(),
            max_watched_repos: u32::try_from(MAX_WATCHED_REPOS).unwrap_or(u32::MAX),
            notifications: settings.notifications,
        }
    }
```

**Cambio 4** (líneas 143-146 del archivo actual)

**ANTES:**

```rust
    #[ts(optional)]
    pub watched_repos: Option<Vec<WatchedRepo>>,
}
```

**DESPUÉS:**

```rust
    #[ts(optional)]
    pub watched_repos: Option<Vec<WatchedRepo>>,
    /// Notificaciones (reemplaza todas las preferencias).
    #[ts(optional)]
    pub notifications: Option<NotificationPrefs>,
}
```

**Cambio 5** (líneas 153-156 del archivo actual)

**ANTES:**

```rust
        if let Some(repos) = self.watched_repos {
            settings.watched_repos = repos;
        }
    }
```

**DESPUÉS:**

```rust
        if let Some(repos) = self.watched_repos {
            settings.watched_repos = repos;
        }
        if let Some(notifications) = self.notifications {
            settings.notifications = notifications;
        }
    }
```

**Cambio 6** (líneas 260-263 del archivo actual)

**ANTES:**

```rust

    #[test]
    fn el_parche_rechaza_campos_desconocidos() {
        let result = serde_json::from_value::<SettingsPatch>(serde_json::json!({"layer": "top"}));
```

**DESPUÉS:**

```rust

    #[test]
    fn el_parche_reemplaza_las_preferencias_de_notificaciones() {
        let mut settings = Settings::default();
        let patch: SettingsPatch = serde_json::from_value(serde_json::json!({
            "notifications": {
                "enabled": true,
                "reviewRequested": false,
                "changesRequested": true,
                "closed": false
            }
        }))
        .unwrap();

        patch.apply(&mut settings);

        assert!(!settings.notifications.review_requested);
        assert!(!settings.notifications.closed);
        assert_eq!(
            settings.poll_interval_minutes,
            Settings::default().poll_interval_minutes
        );
    }

    #[test]
    fn el_parche_rechaza_campos_desconocidos() {
        let result = serde_json::from_value::<SettingsPatch>(serde_json::json!({"layer": "top"}));
```


**Por qué:** El parche reemplaza las preferencias enteras: la UI siempre manda el objeto completo.

### Paso 6: Módulo de notificaciones

**Archivo:** `src-tauri/src/notify.rs`
**Líneas:** 1-553 (nuevo)
**Resuelve:** N2, N3, N4, N8, N9, N10, N11

**DESPUÉS (archivo completo):**

```rust
//! Notificaciones del sistema (R12). El poller pasa los eventos de cada ciclo a [`plan`],
//! una función pura que decide qué avisar, y [`deliver`] los muestra con
//! `tauri-plugin-notification`.
//!
//! Qué se avisa (solo eventos que me involucran):
//! - **Te piden revisar**: PR nuevo o listo para revisar donde soy revisor (no autor),
//!   o uno que había quitado y vuelve.
//! - **Piden cambios en tu PR**: soy el autor.
//! - **Tu PR se mergeó / se rechazó**: soy el autor.
//!
//! El primer ciclo de cada ejecución (y el primero después de cambiar de cuenta) no avisa:
//! el poller no pasa una referencia de tiempo (`since`). Un PR "nuevo" solo se avisa si
//! se actualizó después del ciclo exitoso anterior: así no avisan los PRs viejos que
//! aparecen al seguir un repo o cuando una fuente que fallaba vuelve a responder.
//!
//! El clic en un aviso abre el PR con la URL **guardada en Rust** (la misma validación
//! que `open_pr`): el aviso solo lleva un número que se busca en [`NotifyState`].

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::{DateTime, TimeDelta, Utc};
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_notification::NotificationExt;

use crate::error::AppResult;
use crate::settings::NotificationPrefs;
use crate::tracker::model::{PrKey, TrackerEvent};
use crate::window;

/// Margen por desfase entre el reloj local y el de Bitbucket.
const CLOCK_MARGIN: TimeDelta = TimeDelta::minutes(5);
/// Con más avisos que esto en un ciclo, se muestra uno solo con el resumen.
const MAX_INDIVIDUAL: usize = 3;
/// Largo máximo del título de un PR dentro de un aviso.
const MAX_TITLE_CHARS: usize = 120;
/// Avisos recordados para el clic (los más viejos se olvidan).
const MAX_TRACKED_CLICKS: usize = 50;

/// Tipo de aviso (cada uno tiene su interruptor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    /// Me piden revisar.
    ReviewRequested,
    /// Piden cambios en un PR mío.
    ChangesRequested,
    /// Un PR mío se mergeó o se rechazó.
    Closed,
}

/// Qué hacer al hacer clic en un aviso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClickTarget {
    /// Abrir el PR (si todavía se sigue).
    Pr(PrKey),
    /// Traer el widget al frente.
    Widget,
}

/// Un aviso listo para mostrar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Título del aviso.
    pub title: String,
    /// Texto.
    pub body: String,
    /// Destino del clic.
    pub target: ClickTarget,
}

/// Decide qué avisar a partir de los eventos de un ciclo.
///
/// `since` es el inicio del ciclo exitoso anterior: un PR nuevo solo se avisa si se
/// actualizó después (con un margen por desfase de relojes).
pub fn plan(
    events: &[TrackerEvent],
    prefs: &NotificationPrefs,
    since: DateTime<Utc>,
) -> Vec<Notice> {
    if !prefs.enabled {
        return Vec::new();
    }
    let threshold = since - CLOCK_MARGIN;
    let notices: Vec<(NoticeKind, Notice)> = events
        .iter()
        .filter_map(|event| notice_for(event, threshold))
        .filter(|(kind, _)| allowed(prefs, *kind))
        .collect();
    if notices.len() <= MAX_INDIVIDUAL {
        return notices.into_iter().map(|(_, notice)| notice).collect();
    }
    vec![summary(&notices)]
}

fn allowed(prefs: &NotificationPrefs, kind: NoticeKind) -> bool {
    match kind {
        NoticeKind::ReviewRequested => prefs.review_requested,
        NoticeKind::ChangesRequested => prefs.changes_requested,
        NoticeKind::Closed => prefs.closed,
    }
}

fn notice_for(event: &TrackerEvent, threshold: DateTime<Utc>) -> Option<(NoticeKind, Notice)> {
    match event {
        TrackerEvent::Added {
            key,
            title,
            repo_full_name,
            is_author: false,
            is_reviewer: true,
            draft: false,
            updated_on,
        } if *updated_on >= threshold => Some(review(
            key,
            "Nuevo PR para revisar",
            format!("{repo_full_name}: {}", short(title)),
        )),
        TrackerEvent::ReadyForReview {
            key,
            title,
            repo_full_name,
            is_author: false,
            is_reviewer: true,
        } => Some(review(
            key,
            "PR listo para revisar",
            format!("{repo_full_name}: {}", short(title)),
        )),
        TrackerEvent::ChangesRequested {
            key,
            title,
            by,
            is_author: true,
            ..
        }
        | TrackerEvent::Reappeared {
            key,
            title,
            by,
            is_author: true,
            ..
        } => Some((
            NoticeKind::ChangesRequested,
            Notice {
                title: "Piden cambios en tu PR".to_owned(),
                body: with_names(title, by),
                target: ClickTarget::Pr(key.clone()),
            },
        )),
        TrackerEvent::Reappeared {
            key,
            title,
            by,
            is_reviewer: true,
            ..
        } => Some(review(
            key,
            "Volvió un PR que habías quitado",
            with_names(title, by),
        )),
        TrackerEvent::Merged {
            title,
            is_author: true,
            ..
        } => Some((
            NoticeKind::Closed,
            Notice {
                title: "Tu PR se mergeó".to_owned(),
                body: short(title),
                // Ya no se sigue: no hay URL guardada para abrir.
                target: ClickTarget::Widget,
            },
        )),
        TrackerEvent::Declined {
            key,
            title,
            is_author: true,
        } => Some((
            NoticeKind::Closed,
            Notice {
                title: "Tu PR se rechazó".to_owned(),
                body: short(title),
                target: ClickTarget::Pr(key.clone()),
            },
        )),
        _ => None,
    }
}

fn review(key: &PrKey, title: &str, body: String) -> (NoticeKind, Notice) {
    (
        NoticeKind::ReviewRequested,
        Notice {
            title: title.to_owned(),
            body,
            target: ClickTarget::Pr(key.clone()),
        },
    )
}

fn with_names(title: &str, by: &[String]) -> String {
    if by.is_empty() {
        short(title)
    } else {
        format!("{} (por {})", short(title), by.join(", "))
    }
}

/// Recorta el título a [`MAX_TITLE_CHARS`] caracteres (no bytes).
fn short(title: &str) -> String {
    if title.chars().count() <= MAX_TITLE_CHARS {
        return title.to_owned();
    }
    let mut cut: String = title.chars().take(MAX_TITLE_CHARS - 1).collect();
    cut.push('…');
    cut
}

fn summary(notices: &[(NoticeKind, Notice)]) -> Notice {
    let count = |kind| notices.iter().filter(|(k, _)| *k == kind).count();
    let closed = count(NoticeKind::Closed);
    let parts: Vec<String> = [
        (count(NoticeKind::ReviewRequested), "para revisar"),
        (count(NoticeKind::ChangesRequested), "con cambios pedidos"),
        (closed, if closed == 1 { "cerrado" } else { "cerrados" }),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, label)| format!("{n} {label}"))
    .collect();
    Notice {
        title: format!("{} novedades en tus PRs", notices.len()),
        body: parts.join(", "),
        target: ClickTarget::Widget,
    }
}

/// Avisos mostrados en esta ejecución y su destino, para resolver el clic.
#[derive(Debug, Default)]
pub struct NotifyState {
    clicks: Mutex<Clicks>,
}

#[derive(Debug, Default)]
struct Clicks {
    last_id: i32,
    targets: VecDeque<(i32, ClickTarget)>,
}

impl NotifyState {
    /// Guarda el destino y devuelve el id del aviso (positivo, distinto de los recordados).
    fn register(&self, target: ClickTarget) -> i32 {
        let mut clicks = self.lock();
        clicks.last_id = if clicks.last_id == i32::MAX {
            1
        } else {
            clicks.last_id + 1
        };
        let id = clicks.last_id;
        clicks.targets.push_back((id, target));
        while clicks.targets.len() > MAX_TRACKED_CLICKS {
            clicks.targets.pop_front();
        }
        id
    }

    /// Destino de un aviso, si todavía se recuerda.
    fn target(&self, id: i32) -> Option<ClickTarget> {
        self.lock()
            .targets
            .iter()
            .find(|(known, _)| *known == id)
            .map(|(_, target)| target.clone())
    }

    fn lock(&self) -> MutexGuard<'_, Clicks> {
        self.clicks.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Muestra los avisos. Un error solo se registra: nunca corta la sincronización.
pub fn deliver<R: Runtime>(app: &AppHandle<R>, notices: Vec<Notice>) {
    let Some(state) = app.try_state::<NotifyState>() else {
        return;
    };
    for notice in notices {
        let id = state.register(notice.target);
        let shown = app
            .notification()
            .builder()
            .id(id)
            .title(notice.title)
            .body(notice.body)
            .show();
        if let Err(err) = shown {
            eprintln!("[pr-widget] no se pudo mostrar una notificación: {err}");
        }
    }
}

/// Clic en un aviso (`tap`): abre el PR o, si ya no se sigue, trae el widget al frente.
pub fn handle_click<R: Runtime>(app: &AppHandle<R>, id: i32) {
    let Some(target) = app
        .try_state::<NotifyState>()
        .and_then(|state| state.target(id))
    else {
        return;
    };
    let result = match target {
        ClickTarget::Pr(key) => {
            crate::commands::open_tracked_pr(app, &key).or_else(|_| show_widget(app))
        }
        ClickTarget::Widget => show_widget(app),
    };
    if let Err(err) = result {
        eprintln!("[pr-widget] clic en una notificación: {}", err.code());
    }
}

fn show_widget<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    let widget = window::widget_window(app)?;
    widget.show()?;
    widget.set_focus()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracker::model::test_support::at;

    const KEY: &str = "{00000000-0000-4000-8000-0000000000a1}#1";

    fn prefs() -> NotificationPrefs {
        NotificationPrefs::default()
    }

    fn added(is_author: bool, is_reviewer: bool, draft: bool, updated: i64) -> TrackerEvent {
        TrackerEvent::Added {
            key: KEY.into(),
            title: "Agrega login".into(),
            repo_full_name: "acme/web".into(),
            is_author,
            is_reviewer,
            draft,
            updated_on: at(updated),
        }
    }

    fn changes(is_author: bool) -> TrackerEvent {
        TrackerEvent::ChangesRequested {
            key: KEY.into(),
            title: "Agrega login".into(),
            by: vec!["Carla Ruiz".into()],
            is_author,
            is_reviewer: !is_author,
        }
    }

    #[test]
    fn avisa_un_pr_nuevo_para_revisar() {
        let notices = plan(&[added(false, true, false, 10)], &prefs(), at(10));

        assert_eq!(
            notices,
            vec![Notice {
                title: "Nuevo PR para revisar".into(),
                body: "acme/web: Agrega login".into(),
                target: ClickTarget::Pr(KEY.into()),
            }]
        );
    }

    #[test]
    fn no_avisa_pr_propio_borrador_ni_viejo() {
        let events = [
            added(true, false, false, 10),
            added(true, true, false, 10),
            added(false, true, true, 10),
            // Actualizado antes del ciclo anterior (fuera del margen de 5 min).
            added(false, true, false, 0),
        ];

        assert!(plan(&events, &prefs(), at(10)).is_empty());
    }

    #[test]
    fn el_margen_cubre_el_desfase_de_relojes() {
        assert_eq!(
            plan(&[added(false, true, false, 6)], &prefs(), at(10)).len(),
            1
        );
    }

    #[test]
    fn listo_para_revisar_avisa_al_revisor() {
        let event = TrackerEvent::ReadyForReview {
            key: KEY.into(),
            title: "Agrega login".into(),
            repo_full_name: "acme/web".into(),
            is_author: false,
            is_reviewer: true,
        };

        let notices = plan(&[event], &prefs(), at(0));

        assert_eq!(notices[0].title, "PR listo para revisar");
    }

    #[test]
    fn pedido_de_cambios_solo_si_soy_el_autor() {
        assert!(plan(&[changes(false)], &prefs(), at(0)).is_empty());

        let notices = plan(&[changes(true)], &prefs(), at(0));

        assert_eq!(
            notices,
            vec![Notice {
                title: "Piden cambios en tu PR".into(),
                body: "Agrega login (por Carla Ruiz)".into(),
                target: ClickTarget::Pr(KEY.into()),
            }]
        );
    }

    #[test]
    fn reaparecido_segun_el_rol() {
        let reappeared = |is_author| TrackerEvent::Reappeared {
            key: KEY.into(),
            title: "Agrega login".into(),
            by: vec!["Carla Ruiz".into()],
            is_author,
            is_reviewer: !is_author,
        };

        assert_eq!(
            plan(&[reappeared(true)], &prefs(), at(0))[0].title,
            "Piden cambios en tu PR"
        );
        assert_eq!(
            plan(&[reappeared(false)], &prefs(), at(0))[0].title,
            "Volvió un PR que habías quitado"
        );
    }

    #[test]
    fn cerrados_solo_si_soy_el_autor() {
        let merged = |is_author| TrackerEvent::Merged {
            key: KEY.into(),
            title: "Agrega login".into(),
            is_author,
        };
        let declined = TrackerEvent::Declined {
            key: KEY.into(),
            title: "Agrega login".into(),
            is_author: true,
        };

        assert!(plan(&[merged(false)], &prefs(), at(0)).is_empty());
        let notices = plan(&[merged(true), declined], &prefs(), at(0));

        assert_eq!(notices[0].title, "Tu PR se mergeó");
        assert_eq!(notices[0].target, ClickTarget::Widget);
        assert_eq!(notices[1].title, "Tu PR se rechazó");
        assert_eq!(notices[1].target, ClickTarget::Pr(KEY.into()));
    }

    #[test]
    fn ignora_eventos_que_no_avisan() {
        let events = [
            TrackerEvent::Updated { key: KEY.into() },
            TrackerEvent::Removed { key: KEY.into() },
        ];

        assert!(plan(&events, &prefs(), at(0)).is_empty());
    }

    #[test]
    fn respeta_los_interruptores() {
        let events = [added(false, true, false, 10), changes(true)];
        let off = NotificationPrefs {
            enabled: false,
            ..prefs()
        };
        let no_review = NotificationPrefs {
            review_requested: false,
            ..prefs()
        };

        assert!(plan(&events, &off, at(10)).is_empty());
        let notices = plan(&events, &no_review, at(10));
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].title, "Piden cambios en tu PR");
    }

    #[test]
    fn hasta_tres_avisos_van_por_separado_y_mas_se_resumen() {
        let three = vec![added(false, true, false, 10); 3];
        assert_eq!(plan(&three, &prefs(), at(10)).len(), 3);

        let mut five = vec![added(false, true, false, 10); 3];
        five.push(changes(true));
        five.push(TrackerEvent::Declined {
            key: KEY.into(),
            title: "x".into(),
            is_author: true,
        });

        assert_eq!(
            plan(&five, &prefs(), at(10)),
            vec![Notice {
                title: "5 novedades en tus PRs".into(),
                body: "3 para revisar, 1 con cambios pedidos, 1 cerrado".into(),
                target: ClickTarget::Widget,
            }]
        );
    }

    #[test]
    fn recorta_titulos_largos_por_caracteres() {
        let long = "á".repeat(200);

        let cut = short(&long);

        assert_eq!(cut.chars().count(), MAX_TITLE_CHARS);
        assert!(cut.ends_with('…'));
        assert_eq!(short("corto"), "corto");
    }

    #[test]
    fn recuerda_los_ultimos_destinos_para_el_clic() {
        let state = NotifyState::default();
        let first = state.register(ClickTarget::Widget);
        for _ in 0..MAX_TRACKED_CLICKS {
            state.register(ClickTarget::Pr(KEY.into()));
        }
        let last = state.register(ClickTarget::Widget);

        assert!(first > 0 && last > first);
        assert_eq!(state.target(first), None, "el más viejo se olvida");
        assert_eq!(state.target(last), Some(ClickTarget::Widget));
        assert_eq!(state.target(last - 1), Some(ClickTarget::Pr(KEY.into())));
    }

    #[test]
    fn el_id_vuelve_a_uno_al_llegar_al_maximo() {
        let state = NotifyState::default();
        state.lock().last_id = i32::MAX - 1;

        assert_eq!(state.register(ClickTarget::Widget), i32::MAX);
        assert_eq!(state.register(ClickTarget::Widget), 1);
    }
}
```

**Por qué:** `plan` es pura y tiene un test por regla (rol, borrador, margen de reloj, interruptores, agrupado, textos). `deliver` nunca corta el ciclo. El clic se resuelve con un id guardado en Rust (`NotifyState`, últimos 50) y abre la URL con `open_tracked_pr`. **N9:** en escritorio el plugin no pide permiso (`permission_state` siempre es `Granted`); macOS lo pide solo la primera vez que se muestra un aviso, así que no hace falta código.

### Paso 7: Disparar las notificaciones después de cada ciclo exitoso

**Archivo:** `src-tauri/src/poller.rs`
**Líneas:** `PollerState`, `CycleReport`, `sync_once`, tests
**Resuelve:** N2, N4, N12

**Cambio 1** (líneas 28-33 del archivo actual)

**ANTES:**

```rust
use crate::dto::{Snapshot, SyncPhase, SyncStatus};
use crate::error::{AppError, AppResult};
use crate::settings::{SettingsState, WatchedRepo};
use crate::tracker::model::pr_key;
use crate::tracker::reconcile::{
    LookupResult, Observation, needs_build_refresh, pending_lookups, summarize_builds,
```

**DESPUÉS:**

```rust
use crate::dto::{Snapshot, SyncPhase, SyncStatus};
use crate::error::{AppError, AppResult};
use crate::notify;
use crate::settings::{SettingsState, WatchedRepo};
use crate::tracker::model::{TrackerEvent, pr_key};
use crate::tracker::reconcile::{
    LookupResult, Observation, needs_build_refresh, pending_lookups, summarize_builds,
```

**Cambio 2** (líneas 68-71 del archivo actual)

**ANTES:**

```rust
    status: Mutex<SyncStatus>,
    client: Mutex<ClientSlot>,
}
```

**DESPUÉS:**

```rust
    status: Mutex<SyncStatus>,
    client: Mutex<ClientSlot>,
    /// Inicio del último ciclo exitoso y la generación de credenciales con la que corrió:
    /// es la referencia de las notificaciones (ver [`notify::plan`]).
    last_success: Mutex<Option<(u64, DateTime<Utc>)>>,
}
```

**Cambio 3** (líneas 76-79 del archivo actual)

**ANTES:**

```rust
            status: Mutex::new(SyncStatus::initial()),
            client: Mutex::new(ClientSlot::default()),
        }
    }
```

**DESPUÉS:**

```rust
            status: Mutex::new(SyncStatus::initial()),
            client: Mutex::new(ClientSlot::default()),
            last_success: Mutex::new(None),
        }
    }
```

**Cambio 4** (líneas 122-125 del archivo actual)

**ANTES:**

```rust
    fn is_current(&self, generation: u64) -> bool {
        lock(&self.client).generation == generation
    }
}
```

**DESPUÉS:**

```rust
    fn is_current(&self, generation: u64) -> bool {
        lock(&self.client).generation == generation
    }

    /// Registra un ciclo exitoso que empezó en `started` y devuelve el inicio del anterior
    /// **con las mismas credenciales**. `None` en el primer ciclo de la ejecución y en el
    /// primero después de cambiar de cuenta: esos ciclos no notifican.
    fn record_success(&self, generation: u64, started: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let mut last = lock(&self.last_success);
        let previous = last
            .filter(|(known, _)| *known == generation)
            .map(|(_, at)| at);
        *last = Some((generation, started));
        previous
    }
}
```

**Cambio 5** (líneas 212-216 del archivo actual)

**ANTES:**

```rust

/// Resumen de un ciclo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CycleReport {
    /// Fuentes consultadas (workspaces + repos seguidos).
```

**DESPUÉS:**

```rust

/// Resumen de un ciclo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CycleReport {
    /// Fuentes consultadas (workspaces + repos seguidos).
```

**Cambio 6** (líneas 218-223 del archivo actual)

**ANTES:**

```rust
    /// Fuentes con error (incluidas las que respondieron 403/404).
    pub failed_sources: usize,
    /// Eventos de dominio producidos.
    pub events: usize,
}
```

**DESPUÉS:**

```rust
    /// Fuentes con error (incluidas las que respondieron 403/404).
    pub failed_sources: usize,
    /// Eventos de dominio producidos (alimentan las notificaciones).
    pub events: Vec<TrackerEvent>,
}
```

**Cambio 7** (líneas 329-333 del archivo actual)

**ANTES:**

```rust
        sources: workspaces.len() + watched.len(),
        failed_sources,
        events: events.len(),
    }))
}
```

**DESPUÉS:**

```rust
        sources: workspaces.len() + watched.len(),
        failed_sources,
        events,
    }))
}
```

**Cambio 8** (líneas 387-391 del archivo actual)

**ANTES:**

```rust
            emit_snapshot(app);
            let store = app.state::<TrackerStore>();
            run_cycle(
                &client,
                &store,
```

**DESPUÉS:**

```rust
            emit_snapshot(app);
            let store = app.state::<TrackerStore>();
            let started = Utc::now();
            let result = run_cycle(
                &client,
                &store,
```

**Cambio 9** (líneas 394-398 del archivo actual)

**ANTES:**

```rust
                || poller.is_current(generation),
            )
            .await
        }
        Err(err) => Err(err),
```

**DESPUÉS:**

```rust
                || poller.is_current(generation),
            )
            .await;
            if let Ok(Some(report)) = &result
                && let Some(since) = poller.record_success(generation, started)
            {
                // Preferencias actuales: pueden haber cambiado durante el ciclo.
                let prefs = app.state::<SettingsState>().current().notifications;
                notify::deliver(app, notify::plan(&report.events, &prefs, since));
            }
            result
        }
        Err(err) => Err(err),
```

**Cambio 10** (líneas 403-407 del archivo actual)

**ANTES:**

```rust
            eprintln!(
                "[pr-widget] sincronización: {} eventos, {} de {} fuentes con error",
                report.events, report.failed_sources, report.sources
            );
            let message = (report.failed_sources > 0).then(|| {
```

**DESPUÉS:**

```rust
            eprintln!(
                "[pr-widget] sincronización: {} eventos, {} de {} fuentes con error",
                report.events.len(),
                report.failed_sources,
                report.sources
            );
            let message = (report.failed_sources > 0).then(|| {
```

**Cambio 11** (líneas 614-624 del archivo actual)

**ANTES:**

```rust

        assert_eq!(
            report,
            CycleReport {
                sources: 2,
                failed_sources: 0,
                events: 2
            }
        );
        let state = store.snapshot();
        let mine = &state.prs[&pr_key(REPO_WEB, 7)];
```

**DESPUÉS:**

```rust

        assert_eq!(
            (report.sources, report.failed_sources, report.events.len()),
            (2, 0, 2)
        );
        // Los eventos llevan el rol: lo necesitan las notificaciones.
        assert!(report.events.iter().any(|event| matches!(
            event,
            TrackerEvent::Added {
                is_author: true,
                ..
            }
        )));
        assert!(report.events.iter().any(|event| matches!(
            event,
            TrackerEvent::Added {
                is_author: false,
                is_reviewer: true,
                ..
            }
        )));
        let state = store.snapshot();
        let mine = &state.prs[&pr_key(REPO_WEB, 7)];
```

**Cambio 12** (líneas 708-712 del archivo actual)

**ANTES:**

```rust
            .unwrap();

        assert_eq!(report.events, 1);
        assert!(store.snapshot().prs.is_empty());
    }
```

**DESPUÉS:**

```rust
            .unwrap();

        assert_eq!(report.events.len(), 1);
        assert!(store.snapshot().prs.is_empty());
    }
```

**Cambio 13** (líneas 884-887 del archivo actual)

**ANTES:**

```rust
    }

    #[tokio::test]
    async fn wait_vuelve_enseguida_si_la_hora_ya_paso_o_si_lo_despiertan() {
```

**DESPUÉS:**

```rust
    }

    #[test]
    fn el_primer_ciclo_y_el_primero_con_otra_cuenta_no_tienen_referencia() {
        let poller = PollerState::default();
        let t = |minutes| Utc::now() + chrono::Duration::minutes(minutes);
        let (first, second, third) = (t(0), t(2), t(4));

        assert_eq!(poller.record_success(0, first), None);
        assert_eq!(poller.record_success(0, second), Some(first));
        // Credenciales nuevas (otra generación): vuelve a empezar.
        assert_eq!(poller.record_success(1, third), None);
        assert_eq!(poller.record_success(1, t(6)), Some(third));
    }

    #[tokio::test]
    async fn wait_vuelve_enseguida_si_la_hora_ya_paso_o_si_lo_despiertan() {
```


**Por qué:** `record_success` guarda el inicio del ciclo con su generación de credenciales: el primer ciclo de la ejecución o con otra cuenta devuelve `None` y no avisa. Las preferencias se leen al final del ciclo (pueden haber cambiado durante).

### Paso 8: `open_tracked_pr` compartido

**Archivo:** `src-tauri/src/commands.rs`
**Líneas:** `open_pr`
**Resuelve:** N8

**Cambio 1** (líneas 82-90 del archivo actual)

**ANTES:**

```rust
/// una que mande el frontend) y se valida antes de abrirla.
#[tauri::command]
pub fn open_pr(app: AppHandle, store: State<'_, TrackerStore>, key: String) -> AppResult<()> {
    let raw = store
        .snapshot()
        .prs
        .get(&key)
        .map(|pr| pr.url.clone())
        .ok_or_else(|| AppError::InvalidInput("la tarjeta no existe".to_owned()))?;
```

**DESPUÉS:**

```rust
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
```


**Por qué:** El clic en un aviso usa la misma búsqueda por clave y la misma validación de URL que el comando.

### Paso 9: Registrar el plugin, el estado y el manejador del clic

**Archivo:** `src-tauri/src/lib.rs`
**Líneas:** módulos, `setup`
**Resuelve:** N4, N8

**Cambio 1** (líneas 7-10 del archivo actual)

**ANTES:**

```rust
mod error;
mod fs_util;
mod poller;
mod settings;
```

**DESPUÉS:**

```rust
mod error;
mod fs_util;
mod notify;
mod poller;
mod settings;
```

**Cambio 2** (líneas 13-17 del archivo actual)

**ANTES:**

```rust

use tauri::{Manager, Runtime, WindowEvent};

use crate::poller::PollerState;
use crate::settings::{SETTINGS_FILE, SettingsState};
```

**DESPUÉS:**

```rust

use tauri::{Manager, Runtime, WindowEvent};
use tauri_plugin_notification::NotificationExt;

use crate::notify::NotifyState;
use crate::poller::PollerState;
use crate::settings::{SETTINGS_FILE, SettingsState};
```

**Cambio 3** (líneas 24-27 del archivo actual)

**ANTES:**

```rust
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE);
```

**DESPUÉS:**

```rust
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        // Solo se usa desde Rust: ninguna capability habilita sus comandos al frontend.
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE);
```

**Cambio 4** (líneas 32-35 del archivo actual)

**ANTES:**

```rust
            app.manage(TrackerStore::load(tracker_path));
            app.manage(PollerState::default());

            let widget = window::widget_window(app.handle())?;
```

**DESPUÉS:**

```rust
            app.manage(TrackerStore::load(tracker_path));
            app.manage(PollerState::default());
            app.manage(NotifyState::default());
            let handle = app.handle().clone();
            app.notification().on_action(move |performed| {
                if performed.action_id() == "tap"
                    && let Some(notification) = performed.notification()
                {
                    notify::handle_click(&handle, notification.id());
                }
            })?;

            let widget = window::widget_window(app.handle())?;
```


**Por qué:** El manejador corre en un hilo del plugin y solo resuelve `tap`.

### Paso 10: Sección "Notificaciones" provisoria

**Archivo:** `src/windows/settings/SettingsApp.tsx`
**Líneas:** imports, render, nueva sección
**Resuelve:** N6

**Cambio 1** (líneas 1-13 del archivo actual)

**ANTES:**

```tsx
import { type FormEvent, useEffect, useId, useState } from 'react';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import type { AccountInfo } from '../../ipc/bindings/AccountInfo';
import type { RepoOption } from '../../ipc/bindings/RepoOption';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
import type { WatchedRepo } from '../../ipc/bindings/WatchedRepo';
import type { WorkspaceOption } from '../../ipc/bindings/WorkspaceOption';
import {
  clearCredentials,
  errorMessage,
  getAccount,
  getSettings,
  listWorkspaces,
```

**DESPUÉS:**

```tsx
import { type FormEvent, useEffect, useId, useState } from 'react';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import type { AccountInfo } from '../../ipc/bindings/AccountInfo';
import type { NotificationPrefs } from '../../ipc/bindings/NotificationPrefs';
import type { RepoOption } from '../../ipc/bindings/RepoOption';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
import type { WatchedRepo } from '../../ipc/bindings/WatchedRepo';
import type { WorkspaceOption } from '../../ipc/bindings/WorkspaceOption';
import {
  clearCredentials,
  errorMessage,
  getAccount,
  getSettings,
  listWorkspaces,
```

**Cambio 2** (líneas 83-102 del archivo actual)

**ANTES:**

```tsx
        account={account}
        onAccountChange={(next) => {
          setAccount(next);
          setAccountRevision((revision) => revision + 1);
        }}
      />
      {account?.configured && settings && (
        <ReposSection key={accountRevision} settings={settings} onSettingsChange={setSettings} />
      )}
      {settings && <IntervalSection settings={settings} onSettingsChange={setSettings} />}
    </main>
  );
}

type CredentialsSectionProps = {
  account: AccountInfo | null;
  onAccountChange: (account: AccountInfo) => void;
};

function CredentialsSection({ account, onAccountChange }: CredentialsSectionProps) {
```

**DESPUÉS:**

```tsx
        account={account}
        onAccountChange={(next) => {
          setAccount(next);
          setAccountRevision((revision) => revision + 1);
        }}
      />
      {account?.configured && settings && (
        <ReposSection key={accountRevision} settings={settings} onSettingsChange={setSettings} />
      )}
      {settings && <IntervalSection settings={settings} onSettingsChange={setSettings} />}
      {settings && <NotificationsSection settings={settings} onSettingsChange={setSettings} />}
    </main>
  );
}

type CredentialsSectionProps = {
  account: AccountInfo | null;
  onAccountChange: (account: AccountInfo) => void;
};

function CredentialsSection({ account, onAccountChange }: CredentialsSectionProps) {
```

**Cambio 3** (líneas 394-403 del archivo actual)

**ANTES:**

```tsx
        </select>
      </div>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}
```

**DESPUÉS:**

```tsx
        </select>
      </div>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}

const NOTIFICATION_KINDS: ReadonlyArray<{
  key: Exclude<keyof NotificationPrefs, 'enabled'>;
  label: string;
}> = [
  { key: 'reviewRequested', label: 'Me piden revisar un PR' },
  { key: 'changesRequested', label: 'Piden cambios en un PR mío' },
  { key: 'closed', label: 'Un PR mío se mergeó o se rechazó' },
];

function NotificationsSection({ settings, onSettingsChange }: SettingsSectionProps) {
  // Mientras se guarda no se puede cambiar otra cosa: el cambio siguiente se calcularía
  // sobre las preferencias viejas y pisaría al anterior.
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const prefs = settings.notifications;

  async function change(next: NotificationPrefs) {
    setError(null);
    setSaving(true);
    try {
      onSettingsChange(await updateSettings({ notifications: next }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudieron guardar las notificaciones.'));
    } finally {
      setSaving(false);
    }
  }

  return (
    <section className="panel" aria-labelledby="notifications-title">
      <h2 id="notifications-title" className="panel__title">
        Notificaciones
      </h2>
      <label className="checklist__option">
        <input
          type="checkbox"
          checked={prefs.enabled}
          disabled={saving}
          onChange={(event) => void change({ ...prefs, enabled: event.target.checked })}
        />
        Mostrar notificaciones del sistema
      </label>
      <ul className="checklist" aria-label="Tipos de notificación">
        {NOTIFICATION_KINDS.map(({ key, label }) => (
          <li key={key}>
            <label className="checklist__option">
              <input
                type="checkbox"
                checked={prefs[key]}
                disabled={saving || !prefs.enabled}
                onChange={(event) => void change({ ...prefs, [key]: event.target.checked })}
              />
              {label}
            </label>
          </li>
        ))}
      </ul>
      <p className="panel__hint">
        No se avisa lo que ya estaba al abrir la app. Windows y macOS pueden silenciarlas (Asistente
        de concentración / Concentración).
      </p>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}
```


**Por qué:** Mismo patrón que la lista de repos (B2 del Hito 4): todo se deshabilita mientras se guarda; los tipos se deshabilitan con el general apagado.

### Paso 11: Fixture con preferencias

**Archivo:** `src/test/fixtures.ts`
**Líneas:** `settingsView`
**Resuelve:** N6

**Cambio 1** (líneas 44-47 del archivo actual)

**ANTES:**

```ts
    watchedRepos: [],
    maxWatchedRepos: 50,
    ...overrides,
  };
```

**DESPUÉS:**

```ts
    watchedRepos: [],
    maxWatchedRepos: 50,
    notifications: { enabled: true, reviewRequested: true, changesRequested: true, closed: true },
    ...overrides,
  };
```


**Por qué:** El tipo `SettingsView` ahora exige `notifications`.

### Paso 12: Test de la sección

**Archivo:** `src/windows/settings/SettingsApp.test.tsx`
**Líneas:** imports y test nuevo
**Resuelve:** N6

**Cambio 1** (líneas 3-6 del archivo actual)

**ANTES:**

```tsx
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { settingsView } from '../../test/fixtures';
import { SettingsApp } from './SettingsApp';
```

**DESPUÉS:**

```tsx
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
import { settingsView } from '../../test/fixtures';
import { SettingsApp } from './SettingsApp';
```

**Cambio 2** (líneas 140-142 del archivo actual)

**ANTES:**

```tsx
    });
  });
});
```

**DESPUÉS:**

```tsx
    });
  });

  it('guarda las preferencias de notificaciones y apaga los tipos con el general', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockIPC(
      (cmd, args) => {
        if (cmd === 'get_account') return UNCONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'update_settings') {
          updates.push(args);
          const patch = (args as { patch: { notifications: SettingsView['notifications'] } }).patch;
          return settingsView({ notifications: patch.notifications });
        }
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);

    await user.click(await screen.findByRole('checkbox', { name: 'Piden cambios en un PR mío' }));
    await waitFor(() => {
      expect(
        screen.getByRole('checkbox', { name: 'Piden cambios en un PR mío' }),
      ).not.toBeChecked();
    });
    await user.click(screen.getByRole('checkbox', { name: 'Mostrar notificaciones del sistema' }));

    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'Me piden revisar un PR' })).toBeDisabled();
    });
    expect(updates).toEqual([
      {
        patch: {
          notifications: {
            enabled: true,
            reviewRequested: true,
            changesRequested: false,
            closed: true,
          },
        },
      },
      {
        patch: {
          notifications: {
            enabled: false,
            reviewRequested: true,
            changesRequested: false,
            closed: true,
          },
        },
      },
    ]);
  });
});
```


**Por qué:** —

### Paso 13: Arquitectura: notificaciones

**Archivo:** `docs/arquitectura.md`
**Líneas:** eventos, sección nueva, D7, árbol, plan por hitos
**Resuelve:** N13

**Cambio 1** (líneas 168-171 del archivo actual)

**ANTES:**

```markdown
│     ├─ tray.rs              # icono de bandeja/menú
│     ├─ poller.rs            # loop de sincronización, backoff, refresco manual
│     ├─ bitbucket/
│     │  ├─ mod.rs            # validación de slugs y uuids antes de armar URLs
```

**DESPUÉS:**

```markdown
│     ├─ tray.rs              # icono de bandeja/menú
│     ├─ poller.rs            # loop de sincronización, backoff, refresco manual
│     ├─ notify.rs            # notificaciones: qué avisar (puro), entrega y clic
│     ├─ bitbucket/
│     │  ├─ mod.rs            # validación de slugs y uuids antes de armar URLs
```

**Cambio 2** (líneas 211-215 del archivo actual)

**ANTES:**

```markdown
   - `OPEN` pero ya no soy revisor → se elimina.
   - `404/403` (repo borrado o sin acceso) → se elimina.
6. **Reconciliar** (función pura) → nuevo `TrackerState` + lista de eventos de dominio (`Added`, `Updated`, `ChangesRequested`, `Reappeared`, `Merged`, `Declined`, `Removed`). **Los eventos son el punto de extensión para las notificaciones de la v2 (R12).**
7. Persistir (escritura atómica) y emitir `snapshot://updated` al frontend.
```

**DESPUÉS:**

```markdown
   - `OPEN` pero ya no soy revisor → se elimina.
   - `404/403` (repo borrado o sin acceso) → se elimina.
6. **Reconciliar** (función pura) → nuevo `TrackerState` + lista de eventos de dominio (`Added`, `ReadyForReview`, `Updated`, `ChangesRequested`, `Reappeared`, `Merged`, `Declined`, `Removed`). Los que pueden notificar llevan el rol del usuario (autor/revisor). **Alimentan las notificaciones (R12, ver más abajo).**
7. Persistir (escritura atómica) y emitir `snapshot://updated` al frontend.
```

**Cambio 3** (líneas 232-235 del archivo actual)

**ANTES:**

```markdown
- La espera se hace en tramos de 30 s contra la hora del sistema: después de una suspensión, el ciclo atrasado corre apenas la PC despierta.
- Los logs solo muestran conteos y códigos de error: nunca títulos, nombres de repos ni el token.

### Reglas de las tarjetas (dominio)
```

**DESPUÉS:**

```markdown
- La espera se hace en tramos de 30 s contra la hora del sistema: después de una suspensión, el ciclo atrasado corre apenas la PC despierta.
- Los logs solo muestran conteos y códigos de error: nunca títulos, nombres de repos ni el token.

### Notificaciones (R12, Hito 4b)

Después de cada ciclo exitoso, `notify::plan` (función pura) decide qué avisar a partir de los eventos, y `notify::deliver` lo muestra con `tauri-plugin-notification` (solo desde Rust: ninguna capability lo habilita al frontend).

| Aviso                             | Evento                           | Condición                      |
| --------------------------------- | -------------------------------- | ------------------------------ |
| "Nuevo PR para revisar"           | `Added`                          | Revisor, no autor, no borrador |
| "PR listo para revisar"           | `ReadyForReview`                 | Revisor, no autor              |
| "Volvió un PR que habías quitado" | `Reappeared`                     | Revisor, no autor              |
| "Piden cambios en tu PR"          | `ChangesRequested`, `Reappeared` | Autor                          |
| "Tu PR se mergeó / se rechazó"    | `Merged`, `Declined`             | Autor                          |

- **Sin ráfagas:** el primer ciclo de la ejecución y el primero después de cambiar de cuenta no avisan. Un `Added` solo avisa si el PR se actualizó después del inicio del ciclo exitoso anterior (con 5 min de margen por desfase de relojes): así no avisan los PRs viejos que aparecen al seguir un repo o cuando una fuente que fallaba vuelve a responder.
- **Agrupado:** con más de 3 avisos en un ciclo, uno solo: "5 novedades en tus PRs" + desglose.
- **Preferencias:** interruptor general y uno por tipo (`Settings.notifications`), todos encendidos por defecto.
- **Clic:** el aviso solo lleva un número; Rust lo resuelve (`NotifyState`, últimos 50) y abre la URL **guardada** del PR con la misma validación que `open_pr`, o trae el widget al frente (resumen, PR mergeado). En Windows el clic se reporta solo mientras el aviso está en pantalla, no desde el centro de notificaciones.
- **Desarrollo en Windows:** sin instalar, los avisos salen con el nombre y el ícono de PowerShell.
- **Privacidad:** los títulos de los PRs quedan en el centro de notificaciones del sistema (los mismos datos que muestra el widget). Los logs no los incluyen.

### Reglas de las tarjetas (dominio)
```

**Cambio 4** (líneas 345-349 del archivo actual)

**ANTES:**

```markdown
| D5  | **Polling con un único loop y refresco manual por `Notify`**                                                                                        | Webhooks + relay: requiere servidor y admin de repos. Timers múltiples: riesgo de ciclos concurrentes.                          |
| D6  | **Participantes dentro del listado (`fields=+values.participants`), builds solo cuando cambia `updated_on` o hay build en curso, y caché ETag/304** | Pedir el detalle y los builds de cada PR en cada ciclo: multiplica la cuota.                                                    |
| D7  | **Reconciliación como función pura que devuelve eventos**                                                                                           | Lógica dentro del poller: difícil de testear; los eventos alimentan las notificaciones de la v2.                                |
| D8  | **Clave de PR = `repository.uuid#id`**                                                                                                              | `workspace/slug#id`: cambia si se renombra el repo.                                                                             |
| D9  | **Posición calculada a mano con `primary_monitor().work_area()`**                                                                                   | `tauri-plugin-positioner`: usa el monitor actual y no respeta barra de tareas/menú. `window-state`: restauraría otra posición.  |
```

**DESPUÉS:**

```markdown
| D5  | **Polling con un único loop y refresco manual por `Notify`**                                                                                        | Webhooks + relay: requiere servidor y admin de repos. Timers múltiples: riesgo de ciclos concurrentes.                          |
| D6  | **Participantes dentro del listado (`fields=+values.participants`), builds solo cuando cambia `updated_on` o hay build en curso, y caché ETag/304** | Pedir el detalle y los builds de cada PR en cada ciclo: multiplica la cuota.                                                    |
| D7  | **Reconciliación como función pura que devuelve eventos**                                                                                           | Lógica dentro del poller: difícil de testear; los eventos alimentan las notificaciones (R12).                                   |
| D8  | **Clave de PR = `repository.uuid#id`**                                                                                                              | `workspace/slug#id`: cambia si se renombra el repo.                                                                             |
| D9  | **Posición calculada a mano con `primary_monitor().work_area()`**                                                                                   | `tauri-plugin-positioner`: usa el monitor actual y no respeta barra de tareas/menú. `window-state`: restauraría otra posición.  |
```

**Cambio 5** (líneas 369-372 del archivo actual)

**ANTES:**

```markdown
| **3. Tracker**                       | `tracker/*` (modelo, reconcile, view, store) con tests de todas las reglas                                                                                                                                                                                                         | Tests de cada fila de la tabla de reglas                                             |
| **4. Poller + IPC**                  | `poller`, `commands`, eventos, `ts-rs`                                                                                                                                                                                                                                             | Snapshot real llega al frontend                                                      |
| **5. Ventanas y sistema**            | `window` (capa, alto, reposicionamiento), tray, single-instance, autostart, Dock en macOS                                                                                                                                                                                          | Checklist manual Windows/macOS                                                       |
| **6. UI widget**                     | Header, tarjetas, colapsar, modal de quitar, banners, estados vacíos                                                                                                                                                                                                               | Tests Vitest + revisión visual                                                       |
```

**DESPUÉS:**

```markdown
| **3. Tracker**                       | `tracker/*` (modelo, reconcile, view, store) con tests de todas las reglas                                                                                                                                                                                                         | Tests de cada fila de la tabla de reglas                                             |
| **4. Poller + IPC**                  | `poller`, `commands`, eventos, `ts-rs`                                                                                                                                                                                                                                             | Snapshot real llega al frontend                                                      |
| **4b. Notificaciones**               | Eventos con rol, `notify` (plan puro + entrega con `tauri-plugin-notification`), preferencias, clic que abre el PR                                                                                                                                                                 | Tests del plan de avisos + pruebas manuales N1–N9                                    |
| **5. Ventanas y sistema**            | `window` (capa, alto, reposicionamiento), tray, single-instance, autostart, Dock en macOS                                                                                                                                                                                          | Checklist manual Windows/macOS                                                       |
| **6. UI widget**                     | Header, tarjetas, colapsar, modal de quitar, banners, estados vacíos                                                                                                                                                                                                               | Tests Vitest + revisión visual                                                       |
```


**Por qué:** —

### Paso 14: README

**Archivo:** `README.md`
**Líneas:** estado y "Qué hará"
**Resuelve:** N13

**Cambio 1** (líneas 3-7 del archivo actual)

**ANTES:**

```markdown
Widget de escritorio para **Windows** y **macOS** que mantiene a la vista, en la esquina superior derecha de la pantalla, los pull requests de **Bitbucket Cloud** que creaste o en los que sos revisor, hasta que se mergean.

> **Estado:** en desarrollo, Hito 4 de 9 (sincronización con Bitbucket y ventana de configuración provisoria). El widget ya muestra la lista de PRs reales; las tarjetas definitivas llegan en el Hito 6. macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).

## Qué hará
```

**DESPUÉS:**

```markdown
Widget de escritorio para **Windows** y **macOS** que mantiene a la vista, en la esquina superior derecha de la pantalla, los pull requests de **Bitbucket Cloud** que creaste o en los que sos revisor, hasta que se mergean.

> **Estado:** en desarrollo, Hito 4b de 9 (sincronización con Bitbucket, notificaciones y ventana de configuración provisoria). El widget ya muestra la lista de PRs reales; las tarjetas definitivas llegan en el Hito 6. macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).

## Qué hará
```

**Cambio 2** (líneas 12-15 del archivo actual)

**ANTES:**

```markdown
- Ventana detrás de las demás (capa de escritorio) o siempre encima, a elección.
- Repos a seguir configurables. Polling liviano dentro del límite de la API.

## Seguridad en pocas palabras
```

**DESPUÉS:**

```markdown
- Ventana detrás de las demás (capa de escritorio) o siempre encima, a elección.
- Repos a seguir configurables. Polling liviano dentro del límite de la API.
- Notificaciones del sistema cuando te piden revisar, cuando piden cambios en tu PR y cuando tu PR se mergea o se rechaza (se pueden apagar por tipo).

## Seguridad en pocas palabras
```


**Por qué:** —

### Paso 15: Pruebas manuales N1–N9

**Archivo:** `docs/pruebas-manuales.md`
**Líneas:** sección nueva
**Resuelve:** N13

**Cambio 1** (líneas 46-49 del archivo actual)

**ANTES:**

```markdown
| S13 | Suspender la PC más que el intervalo y reanudar                                           | Sincroniza dentro de los 30 s siguientes al despertar.                                                                                              |

## macOS (requiere un compañero con Mac)
```

**DESPUÉS:**

```markdown
| S13 | Suspender la PC más que el intervalo y reanudar                                           | Sincroniza dentro de los 30 s siguientes al despertar.                                                                                              |

## Notificaciones (Hito 4b)

Con la app en marcha y sincronizada (S3). En `pnpm tauri dev` los avisos de Windows salen como "Windows PowerShell": es esperado; repetir N8 con la app instalada.

| #   | Prueba                                                                                      | Esperado                                                                                                                                            |
| --- | ------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| N1  | Abrir la app con PRs ya asignados                                                           | **Ningún** aviso (el primer ciclo no avisa).                                                                                                        |
| N2  | Que alguien te agregue como revisor en un PR (repo seguido) y pulsar **Actualizar**         | "Nuevo PR para revisar" con `repo: título`.                                                                                                         |
| N3  | Crear un PR propio                                                                          | Sin aviso (sos el autor).                                                                                                                           |
| N4  | Que un revisor pida cambios en un PR tuyo                                                   | "Piden cambios en tu PR" con su nombre. Si pide cambios en un PR donde solo sos revisor: sin aviso.                                                 |
| N5  | Mergear un PR tuyo / rechazar otro                                                          | "Tu PR se mergeó" / "Tu PR se rechazó".                                                                                                             |
| N6  | Seguir un repo nuevo que ya tiene PRs donde sos revisor                                     | Sin avisos por esos PRs viejos.                                                                                                                     |
| N7  | Más de 3 novedades en un mismo ciclo (p. ej. intervalo de 10 min)                           | Un solo aviso: "N novedades en tus PRs" + desglose.                                                                                                 |
| N8  | Clic en el aviso mientras está en pantalla                                                  | Abre el PR en el navegador (en el resumen o un mergeado: trae el widget al frente). Anotar si funciona con `pnpm tauri dev` y con la app instalada. |
| N9  | Configuración → apagar "Piden cambios en un PR mío" y repetir N4; después apagar el general | Sin avisos de ese tipo; con el general apagado, ninguno (los demás quedan deshabilitados).                                                          |

## macOS (requiere un compañero con Mac)
```


**Por qué:** Incluye el clic con la app instalada y en desarrollo (N8).

### Paso 16: Privacidad de los avisos

**Archivo:** `SECURITY.md`
**Líneas:** tabla de riesgos
**Resuelve:** N11

**Cambio 1** (líneas 7-20 del archivo actual)

**ANTES:**

```markdown
## Modelo de seguridad

| Riesgo                                 | Mitigación                                                                                                                                                          |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Robo del token desde el disco          | Se guarda solo en el llavero del sistema (Windows Credential Manager / macOS Keychain).                                                                             |
| Robo del token desde la interfaz (XSS) | El token nunca sale de Rust. El contenido de Bitbucket se muestra siempre como texto (ESLint prohíbe `dangerouslySetInnerHTML`). CSP estricta sin contenido remoto. |
| Envío del token a otro host            | Base URL fija `https://api.bitbucket.org/2.0`. Los links de paginación se validan antes de seguirlos. Solo HTTPS.                                                   |
| Permisos excesivos                     | Token con 4 scopes de solo lectura y vencimiento máximo de 1 año, con aviso previo.                                                                                 |
| Comandos sensibles desde una ventana   | Cada comando requiere un permiso explícito por ventana (capabilities de Tauri).                                                                                     |
| Apertura de URLs arbitrarias           | El frontend no puede abrir URLs. Rust abre solo links de PR ya validados (`https://bitbucket.org/`).                                                                |
| Actualización o binario alterado       | Compilar desde el código, o descargar releases con `SHA256SUMS` y updater firmado (Hito 9).                                                                         |
| Dependencias vulnerables               | Lockfiles versionados, Dependabot y auditorías en CI.                                                                                                               |

## Scopes del token
```

**DESPUÉS:**

```markdown
## Modelo de seguridad

| Riesgo                                 | Mitigación                                                                                                                                                                                  |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Robo del token desde el disco          | Se guarda solo en el llavero del sistema (Windows Credential Manager / macOS Keychain).                                                                                                     |
| Robo del token desde la interfaz (XSS) | El token nunca sale de Rust. El contenido de Bitbucket se muestra siempre como texto (ESLint prohíbe `dangerouslySetInnerHTML`). CSP estricta sin contenido remoto.                         |
| Envío del token a otro host            | Base URL fija `https://api.bitbucket.org/2.0`. Los links de paginación se validan antes de seguirlos. Solo HTTPS.                                                                           |
| Permisos excesivos                     | Token con 4 scopes de solo lectura y vencimiento máximo de 1 año, con aviso previo.                                                                                                         |
| Comandos sensibles desde una ventana   | Cada comando requiere un permiso explícito por ventana (capabilities de Tauri).                                                                                                             |
| Apertura de URLs arbitrarias           | El frontend no puede abrir URLs. Rust abre solo links de PR ya validados (`https://bitbucket.org/`).                                                                                        |
| Datos de PRs fuera de la app           | Las notificaciones del sistema muestran títulos de PRs, que quedan en el centro de notificaciones (se pueden apagar en Configuración). Los logs nunca incluyen títulos ni nombres de repos. |
| Actualización o binario alterado       | Compilar desde el código, o descargar releases con `SHA256SUMS` y updater firmado (Hito 9).                                                                                                 |
| Dependencias vulnerables               | Lockfiles versionados, Dependabot y auditorías en CI.                                                                                                                                       |

## Scopes del token
```


**Por qué:** —

### Paso 17: Regenerar los bindings

**Archivo:** `src/ipc/bindings/*.ts`
**Líneas:** 3 archivos (generados)
**Resuelve:** N5

Con `cargo test`:

- `src/ipc/bindings/SettingsPatch.ts` (modificado)
- `src/ipc/bindings/SettingsView.ts` (modificado)
- `src/ipc/bindings/NotificationPrefs.ts` (nuevo)

**Por qué:** La CI comprueba que estén al día.

### Paso 18: Verificación

**Archivo:** ninguno (comandos)
**Resuelve:** todos (comprobación)

```powershell
Set-Location src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test        # regenera los bindings
git status --porcelain -- ../src/ipc/bindings   # sin cambios después de commitear
```

```bash
pnpm check
git grep --untracked -n -i -I -E -f <patrones privados fuera del repo> -- .
```

## Orden de ejecución

1. Paso 1 (dependencia).
2. Pasos 2–3 (eventos): el resto los usa.
3. Pasos 4–5 (preferencias).
4. Paso 6 (`notify.rs`): usa eventos y preferencias.
5. Pasos 7–9 (poller, comandos, `lib.rs`): usan `notify`.
6. Paso 17 (bindings con `cargo test`): el frontend los importa.
7. Pasos 10–12 (frontend).
8. Pasos 13–16 (docs).
9. Paso 18 (verificación).

## Cobertura de gaps

| Gap | Descripción | Paso(s) | Estado |
|---|---|---|---|
| N1 | Rol en los eventos | 2, 3 | Cubierto |
| N2 | Sin ráfagas (filtro `updated_on`, primer ciclo, cambio de cuenta) | 6, 7 | Cubierto |
| N3 | Planificador puro | 6 | Cubierto |
| N4 | Entrega con el plugin, sin cortar el ciclo | 1, 6, 7, 9 | Cubierto |
| N5 | Preferencias persistidas y en el IPC | 4, 5, 17 | Cubierto |
| N6 | UI de preferencias | 10, 11, 12 | Cubierto |
| N7 | Borradores y `ReadyForReview` | 2, 3, 6 | Cubierto |
| N8 | Clic que abre el PR guardado | 6, 8, 9 | Cubierto (V1 hecha; confirmación en N8 manual) |
| N9 | Permiso en macOS | 6 | Cubierto: no hace falta código (ver V1) |
| N10 | Textos | 6 | Cubierto |
| N11 | Privacidad | 6, 16 | Cubierto |
| N12 | Tests de eventos existentes | 3, 7 | Cubierto |
| N13 | Documentación | 13, 14, 15 | Cubierto |

## Checklist de verificación post-implementación

- [ ] fmt, clippy y `cargo test` sin errores; bindings al día.
- [ ] `pnpm check` pasa.
- [ ] Ninguna capability incluye `notification:*`.
- [ ] Ningún log imprime títulos de PR (`grep -n "eprintln" src-tauri/src/notify.rs`).
- [ ] El clic solo abre URLs guardadas en Rust y validadas.
- [ ] Barrido de datos privados limpio.
- [ ] Pruebas manuales N1–N9.
