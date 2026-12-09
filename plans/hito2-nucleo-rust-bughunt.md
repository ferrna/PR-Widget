# Bug hunt: Hito 2, núcleo Rust

**Archivos revisados (15):**
- `src-tauri/Cargo.toml` y `Cargo.lock`
- `src-tauri/src/`:
  - `error.rs`
  - `bitbucket/mod.rs`, `bitbucket/models.rs`, `bitbucket/client.rs`, `bitbucket/endpoints.rs`
  - `credentials.rs`, `settings.rs`, `window.rs`, `commands.rs`, `lib.rs`
- Documentación: `docs/arquitectura.md`, `docs/pruebas-manuales.md` y `README.md`

**Categorías revisadas (todas):**
- Lógica
- Edge cases
- Seguridad
- Race conditions
- Queries: paginación, filtros y `pagelen`; no hay base de datos ni tenants.
- UI: sin cambios de frontend; solo cambia el contrato de errores de `set_layer_mode`.
- Integración: tipos front ↔ back y documentación ↔ código.

| # | Severidad | Archivo:línea | Problema | Decisión |
|---|---|---|---|---|
| B1 | **Medium** | `settings.rs:140-149, 228-236` | **Pérdida de datos.** Si `settings.json` existe pero no se puede leer al arrancar (bloqueado por un antivirus o un sync, o sin permisos), se usan los valores por defecto. El primer `update` (por ejemplo, cambiar la capa) **sobrescribe el archivo real** y se pierden los repos seguidos y la cuenta, por un error que podía ser transitorio. | **Corregido.** `SettingsState` recuerda que el archivo era ilegible y `update` se niega a sobrescribirlo (`settings_io` con un mensaje que pide reiniciar). Test: `archivo_ilegible_no_se_sobrescribe`. |
| B2 | **Medium** | `client.rs:35-37, store_in_cache` | La cota de memoria del caché ETag era de 256 entradas × 1 MiB = **256 MiB en teoría**. | **Corregido.** Tope total de 16 MiB: al superarlo, el caché se vacía (igual que al llegar a 256 entradas). Test: `el_cache_respeta_el_tope_de_bytes`. |
| B3 | Low | `models.rs` (`Participant.role`, `User.uuid`) | Un solo participante o autor con una forma inesperada (sin `role` o sin `uuid`) hace fallar la deserialización de **todo** el listado, y el poller perdería ese ciclo. | **No se corrige ahora.** La API real siempre devolvió esos campos (validado). Tolerar elementos individuales es una decisión del poller (Hito 4): deserializar `values` como `serde_json::Value` y descartar elemento por elemento. Queda anotado para el Hito 4. |
| B4 | Low | `client.rs` (`describe`) | La cadena de causas de un error de red podría incluir la URL de un proxy configurado por variable de entorno **con credenciales** (`http://usuario:clave@proxy`). | **No se corrige ahora.** `without_url` quita la URL de la request; la del proxy depende del mensaje interno de hyper-util y es un caso poco probable entre los usuarios previstos. Se revisa en el Hito 8 (seguridad). Los errores hoy no se escriben en logs persistentes, solo en `eprintln!`. |
| B5 | Low | `settings.rs` (`save`, archivo temporal con nombre fijo) | Dos instancias de la app guardando a la vez podrían pisarse el `.tmp`. Se perdería un cambio y una de las dos recibiría un error. | **No se corrige ahora.** La instancia única (`single-instance`) llega en el Hito 5 y elimina el caso. |
| B6 | Low | `client.rs` (`retry_after_secs`) | Un `Retry-After` enorme (por ejemplo `999999999`) se devuelve tal cual. | **No se corrige ahora.** El valor es informativo: el poller (Hito 4) debe acotarlo (máx. 30 min, ver "Errores y backoff" en la arquitectura). Queda anotado para el Hito 4. |
| B7 | Info | `endpoints.rs` (`verify_token`) | Solo se lee el primer valor de `x-oauth-scopes`; si la API lo partiera en varias cabeceras, faltarían scopes. | Hoy llega en una sola cabecera (validado). |
| B8 | Info | `settings.rs` (`save`) | En macOS no se sincroniza el directorio tras el `rename`: ante un corte de luz justo después podría quedar la versión anterior. | Aceptable para una configuración no crítica. |
| B9 | Info | `settings.rs` | Los campos desconocidos (de una versión más nueva) se descartan al guardar desde una versión vieja. | Aceptable antes de la 1.0. |
| B10 | Info | `commands.rs` (`set_layer_mode`) | Los comandos síncronos corren en el hilo principal y la escritura con `sync_all` lo bloquea unos milisegundos. | Imperceptible con un archivo de menos de 1 KB. |
| B11 | Info | `endpoints.rs` (`missing_scopes`) | Un token con scopes de escritura además de los 4 de lectura se acepta sin aviso. | Avisarlo en la UI de credenciales (Hito 7). |

## Sin hallazgos

- **Seguridad del token:**
  - No aparece en `Debug` ni en `Display`; hay tests para el cliente, el token y los errores del llavero.
  - La cabecera va marcada como sensible.
  - Base fija y solo HTTPS en producción, sin redirects.
  - `next` validado por origen, prefijo y credenciales, incluidos `..` y `%2e%2e`.
- **Inyección:**
  - Slugs y uuids validados antes de armar URLs, y cada segmento se codifica.
  - BBQL escapado, con tests que incluyen el intento `" OR name ~ "`.
- **Integración:**
  - `get_layer_mode` y `set_layer_mode` conservan la firma IPC y el JSON de `LayerMode`.
  - `AppError` se sigue serializando como `{code,message}`.
- **Pánico:**
  - `validate_uuid` comprueba `is_ascii()` antes de cortar.
  - Los `expect` del cliente solo se aplican a constantes (`API_BASE`) y a bases http(s).
  - Los eventos de ventana usan `try_state`.
- **Concurrencia:**
  - El lock de la configuración no cruza ningún `await`.
  - El caché se consulta y se actualiza sin tener el lock tomado durante la request, y el ETag y el cuerpo se toman juntos.
