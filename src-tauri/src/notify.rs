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
//! el poller no llama a [`plan`]. Un PR "nuevo" solo se avisa si su repo ya se había
//! listado bien en el ciclo exitoso anterior: así no avisan los PRs viejos que aparecen al
//! seguir un repo o cuando una fuente que fallaba vuelve a responder. No depende de los
//! relojes ni de si Bitbucket actualiza `updated_on` al agregar un revisor.
//!
//! El clic en un aviso abre el PR con la URL **guardada en Rust** (la misma validación
//! que `open_pr`): el aviso solo lleva un número que se busca en [`NotifyState`].

use std::collections::{HashSet, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_notification::NotificationExt;

use crate::error::AppResult;
use crate::settings::NotificationPrefs;
use crate::tracker::model::{PrKey, TrackerEvent};
use crate::{sound, window};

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
/// `covered_before`: repos seguidos que se listaron bien en el ciclo exitoso anterior. Un
/// PR nuevo de un repo que no está ahí no se avisa (no se sabe si es nuevo).
pub fn plan(
    events: &[TrackerEvent],
    prefs: &NotificationPrefs,
    covered_before: &HashSet<String>,
) -> Vec<Notice> {
    if !prefs.enabled {
        return Vec::new();
    }
    let notices: Vec<(NoticeKind, Notice)> = events
        .iter()
        .filter_map(|event| notice_for(event, covered_before))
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

fn notice_for(
    event: &TrackerEvent,
    covered_before: &HashSet<String>,
) -> Option<(NoticeKind, Notice)> {
    match event {
        TrackerEvent::Added {
            key,
            title,
            repo_full_name,
            is_author: false,
            is_reviewer: true,
            draft: false,
            repo_uuid,
        } if covered_before.contains(repo_uuid) => Some(review(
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

/// Recorta el título a [`MAX_TITLE_CHARS`] caracteres (no bytes) y cambia los caracteres
/// de control (saltos de línea, tabs) por espacios.
fn short(title: &str) -> String {
    let clean = title.chars().map(|c| if c.is_control() { ' ' } else { c });
    if title.chars().count() <= MAX_TITLE_CHARS {
        return clean.collect();
    }
    let mut cut: String = clean.take(MAX_TITLE_CHARS - 1).collect();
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
pub fn deliver<R: Runtime>(app: &AppHandle<R>, notices: Vec<Notice>, sound: bool) {
    let Some(state) = app.try_state::<NotifyState>() else {
        return;
    };
    let mut shown = 0;
    for notice in notices {
        let id = state.register(notice.target);
        #[allow(unused_mut)] // Solo macOS le agrega el sonido.
        let mut builder = app
            .notification()
            .builder()
            .id(id)
            .title(notice.title)
            .body(notice.body);
        // En macOS suena el aviso mismo, solo el primero del ciclo. En Windows el aviso
        // queda mudo y suena `sound::play` (ver `sound.rs`).
        #[cfg(target_os = "macos")]
        if sound && shown == 0 {
            builder = builder.sound(sound::MACOS_SOUND);
        }
        match builder.show() {
            Ok(()) => shown += 1,
            Err(err) => eprintln!("[pr-widget] no se pudo mostrar una notificación: {err}"),
        }
    }
    if sound::should_play(sound, shown) {
        sound::play();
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
    window::bring_to_front(&window::widget_window(app)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPO: &str = "{00000000-0000-4000-8000-0000000000a1}";
    const KEY: &str = "{00000000-0000-4000-8000-0000000000a1}#1";

    fn covered() -> HashSet<String> {
        HashSet::from([REPO.to_owned()])
    }

    fn prefs() -> NotificationPrefs {
        NotificationPrefs::default()
    }

    fn added(is_author: bool, is_reviewer: bool, draft: bool) -> TrackerEvent {
        TrackerEvent::Added {
            key: KEY.into(),
            title: "Agrega login".into(),
            repo_full_name: "acme/web".into(),
            is_author,
            is_reviewer,
            draft,
            repo_uuid: REPO.into(),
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
        let notices = plan(&[added(false, true, false)], &prefs(), &covered());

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
    fn no_avisa_pr_propio_ni_borrador() {
        let events = [
            added(true, false, false),
            added(true, true, false),
            added(false, true, true),
        ];

        assert!(plan(&events, &prefs(), &covered()).is_empty());
    }

    #[test]
    fn no_avisa_pr_nuevo_de_un_repo_que_no_se_listaba_antes() {
        // Repo recién seguido, o que fallaba en el ciclo anterior.
        assert!(plan(&[added(false, true, false)], &prefs(), &HashSet::new()).is_empty());
    }

    #[test]
    fn limpia_caracteres_de_control() {
        assert_eq!(
            short(
                "Agrega
login	(v2)"
            ),
            "Agrega login (v2)"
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

        let notices = plan(&[event], &prefs(), &covered());

        assert_eq!(notices[0].title, "PR listo para revisar");
    }

    #[test]
    fn pedido_de_cambios_solo_si_soy_el_autor() {
        assert!(plan(&[changes(false)], &prefs(), &covered()).is_empty());

        let notices = plan(&[changes(true)], &prefs(), &covered());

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
            plan(&[reappeared(true)], &prefs(), &covered())[0].title,
            "Piden cambios en tu PR"
        );
        assert_eq!(
            plan(&[reappeared(false)], &prefs(), &covered())[0].title,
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

        assert!(plan(&[merged(false)], &prefs(), &covered()).is_empty());
        let notices = plan(&[merged(true), declined], &prefs(), &covered());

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

        assert!(plan(&events, &prefs(), &covered()).is_empty());
    }

    #[test]
    fn respeta_los_interruptores() {
        let events = [added(false, true, false), changes(true)];
        let off = NotificationPrefs {
            enabled: false,
            ..prefs()
        };
        let no_review = NotificationPrefs {
            review_requested: false,
            ..prefs()
        };

        assert!(plan(&events, &off, &covered()).is_empty());
        let notices = plan(&events, &no_review, &covered());
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].title, "Piden cambios en tu PR");
    }

    #[test]
    fn hasta_tres_avisos_van_por_separado_y_mas_se_resumen() {
        let three = vec![added(false, true, false); 3];
        assert_eq!(plan(&three, &prefs(), &covered()).len(), 3);

        let mut five = vec![added(false, true, false); 3];
        five.push(changes(true));
        five.push(TrackerEvent::Declined {
            key: KEY.into(),
            title: "x".into(),
            is_author: true,
        });

        assert_eq!(
            plan(&five, &prefs(), &covered()),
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
