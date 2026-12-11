# Scout: PR Widget en mobile (Android e iOS)

> Fecha: 2026-12-11. Investigación exploratoria, no hay decisión tomada.

## Objetivo

Evaluar cómo llevar PR Widget a dispositivos móviles. En desktop la app es un
widget que queda visible en el escritorio y pollea la API de Bitbucket Cloud
cada 1-10 minutos. En mobile el concepto cambia: lo importante son las
**notificaciones** (te piden revisar, piden cambios, tu PR se mergeó) y una
**lista de PRs** consultable.

## Diferencia fundamental: desktop vs. mobile

En desktop, la app corre un loop de sincronización (`poller.rs`) que consulta
la API cada N minutos, compara con el estado anterior y emite notificaciones
locales. No necesita un servidor.

En mobile eso no funciona igual:

- **Android:** un Foreground Service puede pollear, pero el usuario ve una
  notificación persistente ("PR Widget está ejecutándose") y Android 15 limita
  `dataSync` a 6 horas acumuladas. Funciona, pero no es ideal.
- **iOS:** `BGTaskScheduler` da ventanas de ~30 segundos cada 15+ minutos, y
  solo cuando el SO decide. **Un polling de 1-10 minutos confiable en iOS es
  imposible.** La app cerrada a la fuerza mata todo proceso en background.

La solución estándar en mobile es **push notifications desde un servidor**:
Bitbucket envía un webhook, el servidor lo procesa y manda un push al
teléfono con Firebase Cloud Messaging (Android) o APNs (iOS).

## Tauri 2 mobile: por qué no alcanza

Tauri 2 (GA desde octubre 2024, versión 2.13 en diciembre 2026) tiene soporte
para Android e iOS, pero con limitaciones críticas para este caso:

| Requisito                          | Estado en Tauri mobile                                                         |
| ---------------------------------- | ------------------------------------------------------------------------------ |
| Polling en background              | No confiable en iOS; en Android requiere Foreground Service nativo             |
| Widgets en la home screen          | No soportado. Android Widgets y iOS WidgetKit requieren código nativo separado |
| Push notifications (Firebase/APNs) | No hay plugin oficial; hay plugins comunitarios sin madurez                    |
| Updater automático                 | No aplica en mobile (las tiendas lo manejan)                                   |
| Single-instance                    | No aplica (el SO lo maneja)                                                    |
| Autostart                          | No aplica                                                                      |
| Keyring (token seguro)             | Parcial (plugins comunitarios)                                                 |
| Notificaciones locales             | Sí funciona (`tauri-plugin-notification`)                                      |
| Opener (abrir URL en navegador)    | Sí funciona                                                                    |

El ecosistema de plugins mobile de Tauri es más delgado que el de desktop. La
firma y distribución requieren Android Studio y Xcode, y el proceso es más
lento y frágil que `tauri build` en desktop.

**Veredicto:** Tauri 2 mobile no es viable para una app que necesita
notificaciones push confiables en iOS.

## Opciones de stack para mobile

### 1. React Native + Expo (recomendada)

- **Push notifications** con Firebase Cloud Messaging (Android) y APNs (iOS)
  funcionan bien con `expo-notifications`.
- **Background tasks** con `expo-background-task` son confiables en Android y
  aceptables en iOS (para tareas cortas).
- El 70% del código (UI de lista de PRs, llamadas a la API de Bitbucket) sería
  TypeScript compartido.
- La distribución a Play Store y App Store está bien documentada.
- Tiempo estimado para un MVP funcional: 2-3 semanas (1 dev).

### 2. Flutter

- Capacidades similares a React Native.
- Mejor si el equipo tiene experiencia con Dart o quiere una UI muy
  personalizada.
- Sin ventaja clara sobre React Native para este caso de uso.

### 3. PWA (Progressive Web App)

- Mínimo esfuerzo si se reutiliza el frontend React existente.
- **Descartada para iOS:** no tiene Background Sync ni Periodic Background
  Sync. Las notificaciones push en iOS requieren un Service Worker y solo
  funcionan si el usuario agregó la PWA a la home screen (soporte limitado).
- En Android funciona mejor, pero las limitaciones de iOS la hacen inviable
  como solución cross-platform.

### 4. Nativo (Kotlin + Swift)

- Máximo control: widgets nativos, background perfecto, integración total.
- Doble codebase y doble mantenimiento.
- Overkill para una app relativamente simple.

## Arquitectura propuesta: React Native + backend mínimo

```
┌────────────────────┐     webhook      ┌──────────────────────┐
│  Bitbucket Cloud   │ ───────────────► │  Backend mínimo      │
│  (PR events)       │                  │  (Cloud Function /   │
└────────────────────┘                  │   Lambda / Workers)  │
                                        └──────────┬───────────┘
                                                   │ push (FCM / APNs)
                                        ┌──────────▼───────────┐
                                        │  App mobile          │
                                        │  (React Native)      │
                                        │                      │
                                        │  · Lista de PRs      │
                                        │  · Notificaciones    │
                                        │  · Token en Keychain │
                                        └──────────────────────┘
```

### Componentes

**Backend mínimo** (serverless):

- Recibe webhooks de Bitbucket Cloud (`pullrequest:created`,
  `pullrequest:updated`, `pullrequest:approved`, etc.).
- Filtra por usuario y tipo de evento.
- Envía push notifications vía Firebase Cloud Messaging (Android) y APNs
  (iOS).
- Sin base de datos persistente: solo necesita un registro de tokens de push
  por usuario (Firebase lo maneja, o una tabla mínima en DynamoDB/Firestore).
- Opciones: Firebase Cloud Functions, AWS Lambda, Cloudflare Workers.
  Gratuito o casi gratuito para <1000 usuarios.

**App mobile** (React Native + Expo):

- **Pantalla principal:** lista de PRs agrupados por estado (como el widget
  desktop, pero en una pantalla normal). Se consulta la API de Bitbucket
  directo desde la app (como hace la versión desktop).
- **Notificaciones push:** llegan del backend. Al tocar una, se abre el PR en
  el navegador o en la app de Bitbucket.
- **Configuración:** token de Bitbucket (guardado en el Keychain/Keystore del
  SO), repos seguidos, preferencias de notificaciones.
- **Sin polling:** la lista se refresca al abrir la app y con pull-to-refresh.
  Las notificaciones llegan por push.

### Webhooks de Bitbucket Cloud

Bitbucket Cloud soporta webhooks a nivel de repositorio y de workspace:

- `pullrequest:created` — PR nuevo.
- `pullrequest:updated` — Cambios en un PR (incluye pedidos de revisión).
- `pullrequest:approved` / `pullrequest:unapproved` — Aprobaciones.
- `pullrequest:changes_request_created` — Piden cambios.
- `pullrequest:fulfilled` — Mergeado.
- `pullrequest:rejected` — Rechazado.

Los webhooks se crean vía API (`POST /2.0/repositories/{workspace}/{slug}/hooks`)
con el token del usuario. La app mobile podría registrarlos automáticamente
al seguir un repo.

**Limitación:** los webhooks son por repo, no por usuario. El backend necesita
filtrar los eventos para cada usuario registrado. Esto es sencillo con una
tabla `(repo_uuid, user_uuid) → push_token`.

### Qué se reutiliza del desktop

| Componente                                     | Reutilizable        | Notas                                                    |
| ---------------------------------------------- | ------------------- | -------------------------------------------------------- |
| Lógica de negocio (qué avisar, roles, estados) | Sí, como referencia | Reescribir en TS para React Native                       |
| Tipos de la API de Bitbucket                   | Sí                  | Son interfaces TS                                        |
| Validaciones (slugs, uuids, tokens)            | Sí                  | Funciones puras en TS                                    |
| UI (React)                                     | Parcial             | Los componentes de lista/tarjeta se adaptan              |
| Rust backend (poller, tracker, credentials)    | No                  | Se reemplaza por el backend serverless + Keychain nativo |
| Window management, tray, desktop watcher       | No                  | No aplican en mobile                                     |

### Costos estimados

| Recurso                               | Costo                                          |
| ------------------------------------- | ---------------------------------------------- |
| Firebase Cloud Functions (Spark plan) | Gratis hasta 2M invocaciones/mes               |
| Firebase Cloud Messaging              | Gratis                                         |
| Apple Developer Program               | 99 USD/año (obligatorio para App Store y APNs) |
| Google Play Console                   | 25 USD (pago único)                            |

### Riesgos y consideraciones

- **El token de Bitbucket pasa por el backend** (para registrar los webhooks).
  El backend debería registrar el webhook y olvidar el token, o el usuario
  registra los webhooks manualmente desde Bitbucket. Alternativa: la app mobile
  registra los webhooks directamente desde el teléfono con la API de Bitbucket.
- **Apple Developer Program es obligatorio** para distribuir en App Store y
  para APNs. Sin él no hay notificaciones push en iOS.
- **Mantenimiento del backend:** aunque es mínimo, es un componente más que
  mantener y monitorear.
- **Bitbucket puede limitar webhooks** por repo (20 por defecto). Con muchos
  usuarios siguiendo los mismos repos, podría ser un problema. Solución: un
  webhook por repo compartido por todos los usuarios del backend.

## Alternativa sin backend: solo Android

Si no se quiere mantener un backend, una versión solo Android con polling
en Foreground Service es viable:

- Se reutiliza casi toda la lógica del desktop (polling, tracker, notificaciones).
- El usuario ve una notificación persistente "PR Widget está sincronizando".
- Se distribuye por Play Store o como APK directo.
- **No cubre iOS** (el polling en background es inviable).

Esto se podría hacer con Tauri 2 mobile o con React Native. Con Tauri se
reutiliza el código Rust directamente.

## Resumen de opciones

| Opción                              | Cubre iOS | Necesita backend | Esfuerzo estimado | Notificaciones confiables |
| ----------------------------------- | --------- | ---------------- | ----------------- | ------------------------- |
| React Native + backend (Firebase)   | Sí        | Sí               | 3-4 semanas       | Sí (push)                 |
| React Native solo Android (polling) | No        | No               | 2 semanas         | Sí (local)                |
| Tauri 2 mobile solo Android         | No        | No               | 2 semanas         | Sí (local)                |
| Tauri 2 mobile cross-platform       | Sí*       | No               | 3 semanas         | No en iOS                 |
| PWA                                 | Parcial   | Sí               | 1-2 semanas       | No en iOS                 |

\* Tauri mobile en iOS funcionaría para la lista de PRs, pero no para
notificaciones en background.

## Próximo paso (cuando se retome)

1. Decidir si se cubre iOS o solo Android.
2. Si se cubre iOS: evaluar Firebase Cloud Functions como backend mínimo y
   calcular si el costo del Apple Developer Program (99 USD/año) se justifica.
3. Prototipar el backend de webhooks con un repo de prueba.
4. Prototipar la app mobile con Expo (React Native) y una pantalla de lista
   de PRs + push notifications.
