# Proxy de implementación: sonido en las notificaciones

> Basado en: [plans/sonido-notificaciones-revision.md](./sonido-notificaciones-revision.md)
> Gaps a resolver: A1–A10 (todos).

El código se escribió y verificó en un worktree descartable: `cargo fmt`, `cargo clippy --all-targets -D warnings`, tests de `sound`, `settings`, `notify` y `poller`, `pnpm typecheck`, `pnpm lint` y los tests de Configuración. Los bloques ANTES salen de `git show HEAD:<archivo>` y se comprobó por script que aplicar cada reemplazo reproduce el archivo final.

## Tabla de referencia rápida

| Paso | Archivo | Acción | Líneas | Descripción |
|---|---|---|---|---|
| 1 | `src-tauri/Cargo.toml` | Modificar | antes de `[dev-dependencies]` | Dependencia `windows-sys` solo en Windows |
| 2 | `src-tauri/src/settings.rs` | Modificar | `NotificationPrefs`, `Default`, test | Preferencia `sound` |
| 3 | `src-tauri/src/sound.rs` | Crear | 1-85 (nuevo) | Módulo de sonido |
| 4 | `src-tauri/src/lib.rs` | Modificar | módulos | Registrar el módulo |
| 5 | `src-tauri/src/notify.rs` | Modificar | imports, `deliver` | Un sonido por ciclo |
| 6 | `src-tauri/src/poller.rs` | Modificar | `sync_once` | Pasar la preferencia |
| 7 | `src/ipc/bindings/*.ts` | Generar | 1 archivo (generado) | Regenerar los bindings |
| 8 | `src/windows/settings/SettingsApp.tsx` | Modificar | `NOTIFICATION_KINDS`, `NotificationsSection` | Interruptor "Reproducir sonido" |
| 9 | `src/test/fixtures.ts` | Modificar | `settingsView` | Fixture |
| 10 | `src/windows/settings/SettingsApp.test.tsx` | Modificar | test existente y uno nuevo | Tests de Configuración |
| 11 | `docs/arquitectura.md` | Modificar | "Notificaciones (R12, Hito 4b)" | Arquitectura |
| 12 | `docs/pruebas-manuales.md` | Modificar | tabla de notificaciones | Pruebas manuales N10–N12 |

## Pasos de implementación

### Paso 1: Dependencia `windows-sys` solo en Windows

**Archivo:** `src-tauri/Cargo.toml`
**Líneas:** antes de `[dev-dependencies]`
**Resuelve:** A4

**Cambio 1** (líneas 46-49 del archivo actual)

**ANTES:**

```toml
tauri-plugin-single-instance = "2.5"

[dev-dependencies]
tokio = { version = "1", features = ["macros", "rt"] }
```

**DESPUÉS:**

```toml
tauri-plugin-single-instance = "2.5"

# Sonido de los avisos en Windows (`MessageBeep`) y estado de "No molestar"
# (`SHQueryUserNotificationState`). Ya es dependencia de Tauri: no suma otra versión.
[target.'cfg(windows)'.dependencies]
windows-sys = { version = "0.61", features = [
    "Win32_System_Diagnostics_Debug",
    "Win32_UI_Shell",
    "Win32_UI_WindowsAndMessaging",
] }

[dev-dependencies]
tokio = { version = "1", features = ["macros", "rt"] }
```


**Por qué:** `windows-sys` 0.61.2 ya está en `Cargo.lock` como dependencia de Tauri: no suma otra versión (el lockfile solo agrega la referencia).

### Paso 2: Preferencia `sound`

**Archivo:** `src-tauri/src/settings.rs`
**Líneas:** `NotificationPrefs`, `Default`, test
**Resuelve:** A1, A9

**Cambio 1** (líneas 72-75 del archivo actual)

**ANTES:**

```rust
    /// Un PR mío se mergeó o se rechazó.
    pub closed: bool,
}
```

**DESPUÉS:**

```rust
    /// Un PR mío se mergeó o se rechazó.
    pub closed: bool,
    /// Sonido con los avisos (uno por ciclo).
    pub sound: bool,
}
```

**Cambio 2** (líneas 81-84 del archivo actual)

**ANTES:**

```rust
            changes_requested: true,
            closed: true,
        }
    }
```

**DESPUÉS:**

```rust
            changes_requested: true,
            closed: true,
            sound: true,
        }
    }
```

**Cambio 3** (líneas 336-339 del archivo actual)

**ANTES:**

```rust
        assert_eq!(settings.notifications, NotificationPrefs::default());
        assert!(settings.notifications.enabled && settings.notifications.closed);
    }
```

**DESPUÉS:**

```rust
        assert_eq!(settings.notifications, NotificationPrefs::default());
        assert!(settings.notifications.enabled && settings.notifications.closed);
        assert!(settings.notifications.sound);
    }
```


**Por qué:** Con el `#[serde(default)]` del struct, un archivo anterior carga `sound: true` sin cambiar la versión (lo comprueba el test existente).

### Paso 3: Módulo de sonido

**Archivo:** `src-tauri/src/sound.rs`
**Líneas:** 1-85 (nuevo)
**Resuelve:** A2, A4, A5, A6, A9

**DESPUÉS (archivo completo):**

```rust
//! Sonido de los avisos: uno por ciclo, aunque se muestren varios.
//!
//! - **Windows:** el sonido "Detención crítica" del esquema de sonidos del sistema
//!   (`MessageBeep(MB_ICONHAND)`, el mismo que `SystemSounds.Hand`). Los toasts solo
//!   admiten sonidos `ms-winsoundevent:Notification.*`, así que el aviso queda mudo (el
//!   plugin lo arma con `<audio silent="true"/>` si no se le pide un sonido) y suena acá.
//!   No suena si Windows no está aceptando notificaciones (presentación, pantalla
//!   completa, horas silenciosas).
//! - **macOS:** suena el aviso mismo con [`MACOS_SOUND`] (ver `notify::deliver`).

/// Sonido del sistema de macOS para el primer aviso del ciclo (el más parecido a
/// "Detención crítica").
#[cfg(target_os = "macos")]
pub const MACOS_SOUND: &str = "Basso";

/// Si corresponde sonar: con el sonido encendido y al menos un aviso mostrado.
pub fn should_play(enabled: bool, shown: usize) -> bool {
    enabled && shown > 0
}

/// Si Windows acepta notificaciones según `SHQueryUserNotificationState`. Si la consulta
/// falla (`hresult` negativo), se asume que sí: es preferible un sonido de más a perder
/// el aviso.
#[cfg_attr(not(windows), allow(dead_code))]
fn accepts_notifications(hresult: i32, state: i32) -> bool {
    /// `QUNS_ACCEPTS_NOTIFICATIONS`.
    const ACCEPTS: i32 = 5;
    hresult < 0 || state == ACCEPTS
}

/// Reproduce el sonido de los avisos (ver el módulo). Nunca falla: un error solo se
/// registra.
#[cfg(windows)]
pub fn play() {
    use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
    use windows_sys::Win32::UI::Shell::SHQueryUserNotificationState;
    use windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONHAND;

    let mut state = 0;
    // SAFETY: `state` es un `i32` válido que vive durante toda la llamada.
    let hresult = unsafe { SHQueryUserNotificationState(&mut state) };
    if !accepts_notifications(hresult, state) {
        return;
    }
    // SAFETY: no recibe punteros; solo pide reproducir un sonido del sistema (asíncrono).
    if unsafe { MessageBeep(MB_ICONHAND) } == 0 {
        eprintln!("[pr-widget] no se pudo reproducir el sonido del aviso");
    }
}

/// En macOS suena el aviso mismo; en otros sistemas no hay sonido.
#[cfg(not(windows))]
pub fn play() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suena_una_vez_si_se_mostro_algun_aviso_y_el_sonido_esta_encendido() {
        assert!(should_play(true, 1));
        assert!(should_play(true, 3));
        assert!(!should_play(true, 0));
        assert!(!should_play(false, 2));
    }

    #[test]
    fn respeta_el_estado_de_notificaciones_de_windows() {
        // QUNS_ACCEPTS_NOTIFICATIONS.
        assert!(accepts_notifications(0, 5));
        // Presentación, pantalla completa, horas silenciosas, ocupado, sin usuario.
        for state in [1, 2, 3, 4, 6, 7] {
            assert!(!accepts_notifications(0, state), "estado {state}");
        }
        // La consulta falló: suena igual.
        assert!(accepts_notifications(-2_147_467_259, 0));
    }

    #[cfg(windows)]
    #[test]
    fn la_constante_coincide_con_windows() {
        use windows_sys::Win32::UI::Shell::QUNS_ACCEPTS_NOTIFICATIONS;
        assert_eq!(QUNS_ACCEPTS_NOTIFICATIONS, 5);
    }
}
```

**Por qué:** Las decisiones son funciones puras con tests (`should_play`, `accepts_notifications`); las dos llamadas FFI quedan aisladas con su `SAFETY`. `MessageBeep` es asíncrono: no bloquea el poller.

### Paso 4: Registrar el módulo

**Archivo:** `src-tauri/src/lib.rs`
**Líneas:** módulos
**Resuelve:** A2

**Cambio 1** (líneas 10-13 del archivo actual)

**ANTES:**

```rust
mod poller;
mod settings;
mod tracker;
mod tray;
```

**DESPUÉS:**

```rust
mod poller;
mod settings;
mod sound;
mod tracker;
mod tray;
```


**Por qué:** —

### Paso 5: Un sonido por ciclo

**Archivo:** `src-tauri/src/notify.rs`
**Líneas:** imports, `deliver`
**Resuelve:** A2, A3, A6, A7

**Cambio 1** (líneas 27-31 del archivo actual)

**ANTES:**

```rust
use crate::settings::NotificationPrefs;
use crate::tracker::model::{PrKey, TrackerEvent};
use crate::window;

/// Con más avisos que esto en un ciclo, se muestra uno solo con el resumen.
```

**DESPUÉS:**

```rust
use crate::settings::NotificationPrefs;
use crate::tracker::model::{PrKey, TrackerEvent};
use crate::{sound, window};

/// Con más avisos que esto en un ciclo, se muestra uno solo con el resumen.
```

**Cambio 2** (líneas 282-301 del archivo actual)

**ANTES:**

```rust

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
```

**DESPUÉS:**

```rust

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
```


**Por qué:** Cuenta los avisos que se mostraron bien y suena una vez al final. En macOS el sonido va en el primer aviso.

### Paso 6: Pasar la preferencia

**Archivo:** `src-tauri/src/poller.rs`
**Líneas:** `sync_once`
**Resuelve:** A7

**Cambio 1** (líneas 428-432 del archivo actual)

**ANTES:**

```rust
                // Preferencias actuales: pueden haber cambiado durante el ciclo.
                let prefs = app.state::<SettingsState>().current().notifications;
                notify::deliver(app, notify::plan(&report.events, &prefs, &covered_before));
            }
            result
```

**DESPUÉS:**

```rust
                // Preferencias actuales: pueden haber cambiado durante el ciclo.
                let prefs = app.state::<SettingsState>().current().notifications;
                let notices = notify::plan(&report.events, &prefs, &covered_before);
                notify::deliver(app, notices, prefs.sound);
            }
            result
```


**Por qué:** —

### Paso 7: Regenerar los bindings

**Archivo:** `src/ipc/bindings/*.ts`
**Líneas:** 1 archivo (generado)
**Resuelve:** A9

Con `cargo test`:

- `src/ipc/bindings/NotificationPrefs.ts` (modificado)

**Por qué:** La CI comprueba que estén al día.

### Paso 8: Interruptor "Reproducir sonido"

**Archivo:** `src/windows/settings/SettingsApp.tsx`
**Líneas:** `NOTIFICATION_KINDS`, `NotificationsSection`
**Resuelve:** A8

**Cambio 1** (líneas 406-410 del archivo actual)

**ANTES:**

```tsx

const NOTIFICATION_KINDS: ReadonlyArray<{
  key: Exclude<keyof NotificationPrefs, 'enabled'>;
  label: string;
}> = [
```

**DESPUÉS:**

```tsx

const NOTIFICATION_KINDS: ReadonlyArray<{
  key: Exclude<keyof NotificationPrefs, 'enabled' | 'sound'>;
  label: string;
}> = [
```

**Cambio 2** (líneas 462-468 del archivo actual)

**ANTES:**

```tsx
        ))}
      </ul>
      <p className="panel__hint">
        No se avisa lo que ya estaba al abrir la app. Windows y macOS pueden silenciarlas (Asistente
        de concentración / Concentración).
      </p>
      {error && (
```

**DESPUÉS:**

```tsx
        ))}
      </ul>
      <label className="checklist__option">
        <input
          type="checkbox"
          checked={prefs.sound}
          disabled={saving || !prefs.enabled}
          onChange={(event) => void change({ ...prefs, sound: event.target.checked })}
        />
        Reproducir sonido
      </label>
      <p className="panel__hint">
        No se avisa lo que ya estaba al abrir la app. Suena una vez por actualización, con el sonido
        "Detención crítica" de Windows. Windows y macOS pueden silenciarlas (No molestar /
        Concentración).
      </p>
      {error && (
```


**Por qué:** Mismo patrón que los tipos: deshabilitado mientras guarda y con el general apagado. `NOTIFICATION_KINDS` excluye `sound` del tipo de sus claves.

### Paso 9: Fixture

**Archivo:** `src/test/fixtures.ts`
**Líneas:** `settingsView`
**Resuelve:** A9

**Cambio 1** (líneas 46-50 del archivo actual)

**ANTES:**

```ts
    watchedRepos: [],
    maxWatchedRepos: 50,
    notifications: { enabled: true, reviewRequested: true, changesRequested: true, closed: true },
    ...overrides,
  };
```

**DESPUÉS:**

```ts
    watchedRepos: [],
    maxWatchedRepos: 50,
    notifications: {
      enabled: true,
      reviewRequested: true,
      changesRequested: true,
      closed: true,
      sound: true,
    },
    ...overrides,
  };
```


**Por qué:** `NotificationPrefs` exige `sound`.

### Paso 10: Tests de Configuración

**Archivo:** `src/windows/settings/SettingsApp.test.tsx`
**Líneas:** test existente y uno nuevo
**Resuelve:** A9

**Cambio 1** (líneas 177-184 del archivo actual)

**ANTES:**

```tsx
            enabled: true,
            reviewRequested: true,
            changesRequested: false,
            closed: true,
          },
        },
      },
      {
```

**DESPUÉS:**

```tsx
            enabled: true,
            reviewRequested: true,
            changesRequested: false,
            closed: true,
            sound: true,
          },
        },
      },
      {
```

**Cambio 2** (líneas 187-196 del archivo actual)

**ANTES:**

```tsx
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

**DESPUÉS:**

```tsx
            enabled: false,
            reviewRequested: true,
            changesRequested: false,
            closed: true,
            sound: true,
          },
        },
      },
    ]);
  });

  it('silencia el sonido y lo deshabilita con el general apagado', async () => {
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

    const sound = await screen.findByRole('checkbox', { name: 'Reproducir sonido' });
    expect(sound).toBeChecked();
    await user.click(sound);
    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'Reproducir sonido' })).not.toBeChecked();
    });
    await user.click(screen.getByRole('checkbox', { name: 'Mostrar notificaciones del sistema' }));

    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'Reproducir sonido' })).toBeDisabled();
    });
    expect(updates[0]).toEqual({
      patch: {
        notifications: {
          enabled: true,
          reviewRequested: true,
          changesRequested: true,
          closed: true,
          sound: false,
        },
      },
    });
  });
});
```


**Por qué:** —

### Paso 11: Arquitectura

**Archivo:** `docs/arquitectura.md`
**Líneas:** "Notificaciones (R12, Hito 4b)"
**Resuelve:** A10

**Cambio 1** (líneas 269-273 del archivo actual)

**ANTES:**

```markdown
- **Sin ráfagas:** el primer ciclo de la ejecución y el primero después de cambiar de cuenta no avisan. Un `Added` solo avisa si su repo ya se había listado bien en el ciclo exitoso anterior: así no avisan los PRs viejos que aparecen al seguir un repo o cuando una fuente que fallaba vuelve a responder. No depende de relojes ni de que Bitbucket actualice `updated_on` al agregar un revisor.
- **Agrupado:** con más de 3 avisos en un ciclo, uno solo: "5 novedades en tus PRs" + desglose.
- **Preferencias:** interruptor general y uno por tipo (`Settings.notifications`), todos encendidos por defecto.
- **Clic:** el aviso solo lleva un número; Rust lo resuelve (`NotifyState`, últimos 50) y abre la URL **guardada** del PR con la misma validación que `open_pr`, o trae el widget al frente (resumen, PR mergeado). En Windows el clic se reporta solo mientras el aviso está en pantalla, no desde el centro de notificaciones.
- **Desarrollo en Windows:** sin instalar, los avisos salen con el nombre y el ícono de PowerShell.
```

**DESPUÉS:**

```markdown
- **Sin ráfagas:** el primer ciclo de la ejecución y el primero después de cambiar de cuenta no avisan. Un `Added` solo avisa si su repo ya se había listado bien en el ciclo exitoso anterior: así no avisan los PRs viejos que aparecen al seguir un repo o cuando una fuente que fallaba vuelve a responder. No depende de relojes ni de que Bitbucket actualice `updated_on` al agregar un revisor.
- **Agrupado:** con más de 3 avisos en un ciclo, uno solo: "5 novedades en tus PRs" + desglose.
- **Preferencias:** interruptor general, uno por tipo y uno de sonido (`Settings.notifications`), todos encendidos por defecto.
- **Sonido** (`sound.rs`): uno por ciclo, aunque se muestren varios avisos. En Windows, el aviso queda mudo (sin `sound`, el plugin arma el toast con `<audio silent="true"/>`) y la app reproduce "Detención crítica" del esquema de sonidos del sistema con `MessageBeep(MB_ICONHAND)`, el mismo que `SystemSounds.Hand`: los toasts solo admiten sonidos `ms-winsoundevent:Notification.*`. No suena si `SHQueryUserNotificationState` informa que Windows no acepta notificaciones (presentación, pantalla completa, horas silenciosas); si la consulta falla, suena. En macOS suena el primer aviso del ciclo con el sonido del sistema "Basso" (sin verificar en hardware).
- **Clic:** el aviso solo lleva un número; Rust lo resuelve (`NotifyState`, últimos 50) y abre la URL **guardada** del PR con la misma validación que `open_pr`, o trae el widget al frente (resumen, PR mergeado). En Windows el clic se reporta solo mientras el aviso está en pantalla, no desde el centro de notificaciones.
- **Desarrollo en Windows:** sin instalar, los avisos salen con el nombre y el ícono de PowerShell.
```


**Por qué:** —

### Paso 12: Pruebas manuales N10–N12

**Archivo:** `docs/pruebas-manuales.md`
**Líneas:** tabla de notificaciones
**Resuelve:** A10

**Cambio 1** (líneas 61-75 del archivo actual)

**ANTES:**

```markdown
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

**DESPUÉS:**

```markdown
Con la app en marcha y sincronizada (S3). En `pnpm tauri dev` los avisos de Windows salen como "Windows PowerShell": es esperado; repetir N8 con la app instalada.

| #   | Prueba                                                                                      | Esperado                                                                                                                                                                                                          |
| --- | ------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| N1  | Abrir la app con PRs ya asignados                                                           | **Ningún** aviso (el primer ciclo no avisa).                                                                                                                                                                      |
| N2  | Que alguien te agregue como revisor en un PR (repo seguido) y pulsar **Actualizar**         | "Nuevo PR para revisar" con `repo: título`.                                                                                                                                                                       |
| N3  | Crear un PR propio                                                                          | Sin aviso (sos el autor).                                                                                                                                                                                         |
| N4  | Que un revisor pida cambios en un PR tuyo                                                   | "Piden cambios en tu PR" con su nombre. Si pide cambios en un PR donde solo sos revisor: sin aviso.                                                                                                               |
| N5  | Mergear un PR tuyo / rechazar otro                                                          | "Tu PR se mergeó" / "Tu PR se rechazó".                                                                                                                                                                           |
| N6  | Seguir un repo nuevo que ya tiene PRs donde sos revisor                                     | Sin avisos por esos PRs viejos.                                                                                                                                                                                   |
| N7  | Más de 3 novedades en un mismo ciclo (p. ej. intervalo de 10 min)                           | Un solo aviso: "N novedades en tus PRs" + desglose.                                                                                                                                                               |
| N8  | Clic en el aviso mientras está en pantalla                                                  | Abre el PR en el navegador (en el resumen o un mergeado: trae el widget al frente). Anotar si funciona con `pnpm tauri dev` y con la app instalada.                                                               |
| N9  | Configuración → apagar "Piden cambios en un PR mío" y repetir N4; después apagar el general | Sin avisos de ese tipo; con el general apagado, ninguno (los demás quedan deshabilitados).                                                                                                                        |
| N10 | Repetir N2 y después N7                                                                     | Cada ciclo con avisos suena **una vez** con "Detención crítica" (el sonido de error de Windows), también con 2 o 3 avisos juntos. Si no suena, revisar Panel de control → Sonido → Sonidos → "Detención crítica". |
| N11 | Activar "No molestar" (Windows 11) o una presentación y repetir N2                          | Anotar si suena: el sonido se omite solo si Windows informa que no acepta notificaciones.                                                                                                                         |
| N12 | Configuración → apagar "Reproducir sonido" y repetir N2                                     | El aviso aparece sin sonido. Con el general apagado, el interruptor de sonido queda deshabilitado.                                                                                                                |

## macOS (requiere un compañero con Mac)
```


**Por qué:** —

### Paso 13: Verificación

**Archivo:** ninguno (comandos)
**Resuelve:** todos (comprobación)

```powershell
Set-Location src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test        # regenera los bindings
git status --porcelain -- ../src/ipc/bindings
```

```bash
pnpm check
git grep --untracked -n -i -I -E -f <patrones privados fuera del repo> -- .
```

## Orden de ejecución

1. Paso 1 (dependencia).
2. Paso 2 (preferencia): la usan `notify` y el frontend.
3. Pasos 3–6 (`sound`, `lib`, `notify`, `poller`).
4. Paso 7 (bindings con `cargo test`): el frontend los importa.
5. Pasos 8–10 (frontend y tests).
6. Pasos 11–12 (docs).
7. Paso 13 (verificación).

## Cobertura de gaps

| Gap | Descripción | Paso(s) | Estado |
|---|---|---|---|
| A1 | Preferencia de sonido | 2 | Cubierto |
| A2 | Los avisos suenan | 3, 4, 5 | Cubierto |
| A3 | Un sonido por ciclo | 5 | Cubierto |
| A4 | "Detención crítica" en Windows | 1, 3 | Cubierto |
| A5 | Respetar "No molestar" | 3 | Cubierto (qué informa Windows 11: N11) |
| A6 | macOS | 3, 5 | Cubierto (sin verificar en hardware) |
| A7 | `deliver` recibe la preferencia | 5, 6 | Cubierto |
| A8 | Interruptor en Configuración | 8 | Cubierto |
| A9 | Bindings, fixtures y tests | 2, 3, 7, 9, 10 | Cubierto |
| A10 | Documentación | 11, 12 | Cubierto |

## Checklist de verificación post-implementación

- [ ] fmt, clippy y `cargo test` sin errores; bindings al día.
- [ ] `pnpm check` pasa.
- [ ] `Cargo.lock` no suma versiones nuevas de `windows-sys`.
- [ ] Cada bloque `unsafe` tiene su comentario `SAFETY`.
- [ ] Barrido de datos privados limpio.
- [ ] Pruebas manuales N10–N12.
