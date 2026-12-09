# Pruebas manuales de la ventana

Estas pruebas cubren lo que no se puede automatizar: cómo se comporta la ventana del widget con el sistema operativo. Anotar el resultado de cada punto (✅ / ❌ + observación) en el PR o issue correspondiente.

## Preparación

- Windows: `pnpm tauri dev`, o el instalador generado con `pnpm tauri build` en `src-tauri/target/release/bundle/`.
- macOS: lo mismo, desde una Mac con Xcode Command Line Tools y Rust instalados (ver README).

## Windows

| #   | Prueba                                                                                                                | Esperado                                                                                                                                    |
| --- | --------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| W1  | Iniciar la app                                                                                                        | El widget aparece arriba a la derecha del monitor principal, con margen, sin tapar la barra de tareas. No roba el foco a la ventana activa. |
| W2  | Modo **Fondo**: abrir otra ventana (p. ej. el Explorador) y moverla encima del widget                                 | La otra ventana tapa al widget.                                                                                                             |
| W3  | Modo **Fondo**: hacer clic en una parte visible del widget y después en otra ventana                                  | El widget no queda por encima de las demás ventanas tras perder el foco.                                                                    |
| W4  | Modo **Fondo**: Win+D ("Mostrar escritorio")                                                                          | Anotar si el widget queda visible o se oculta (comportamiento a documentar, no bloqueante).                                                 |
| W5  | Cambiar a **Siempre encima**                                                                                          | El widget queda sobre todas las ventanas, aun al hacer clic en otra.                                                                        |
| W6  | Volver a **Fondo**                                                                                                    | Vuelve a quedar detrás (repetir W2).                                                                                                        |
| W7  | **Quitar** en un PR (en ambos modos)                                                                                  | Recibe foco ("Cancelar" enfocado); Tab alterna entre botones; Esc cancela; "Quitar" saca el PR de la lista.                                 |
| W8  | Escala 125 % y 150 % (Configuración → Pantalla), con la app abierta                                                   | El widget sigue pegado a la esquina superior derecha.                                                                                       |
| W9  | Dos monitores: cambiar cuál es el principal con la app abierta                                                        | Anotar si se reubica. El reposicionamiento periódico llega en el Hito 5; hoy solo reacciona a cambios de escala.                            |
| W10 | Barra de tareas arriba o a la derecha                                                                                 | El widget respeta el área de trabajo.                                                                                                       |
| W11 | Smart App Control (Seguridad de Windows → Control de aplicaciones y navegador)                                        | Anotar si está activado y si el instalador compilado localmente se ejecuta.                                                                 |
| W12 | Con el widget enfocado, Alt+F4; y clic derecho en la barra de tareas → "Cerrar ventana"                               | El widget no se cierra.                                                                                                                     |
| W13 | Cambiar a **Siempre encima**, cerrar la app (Administrador de tareas o Ctrl+C en `pnpm tauri dev`) y volver a abrirla | Arranca en **Siempre encima** (la capa se guarda en `%APPDATA%\io.github.ferrna.prwidget\settings.json`).                                   |

## Sincronización con Bitbucket (Hito 4)

Usar un token de prueba con los 4 scopes de solo lectura (ver README). Tener a mano un PR propio abierto y otro en un repo donde se es revisor.

| #   | Prueba                                                                                    | Esperado                                                                                                                                            |
| --- | ----------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1  | Iniciar la app sin token                                                                  | El panel dice **Sin configurar** y pide el token.                                                                                                   |
| S2  | **Configuración** → pegar un token inválido → **Guardar token**                           | Error en rojo. No se guarda nada (el widget sigue en **Sin configurar**).                                                                           |
| S3  | Guardar un token válido                                                                   | "Token guardado para …". En segundos el widget pasa a **Al día** y lista los PRs propios abiertos.                                                  |
| S4  | Buscar un repo donde se es revisor y marcarlo                                             | Aparece en "Repositorios seguidos". El widget suma los PRs donde se es revisor.                                                                     |
| S5  | Clic en el título de un PR                                                                | Se abre en el navegador.                                                                                                                            |
| S6  | Mergear un PR propio en Bitbucket y pulsar **Actualizar**                                 | Desaparece del widget.                                                                                                                              |
| S7  | Rechazar (decline) un PR y pulsar **Actualizar**                                          | Queda con "· Rechazado".                                                                                                                            |
| S8  | Desconectar la red y pulsar **Actualizar**                                                | **Sin conexión**; los PRs siguen visibles. Al volver la red, se recupera solo en menos de un intervalo.                                             |
| S9  | Cambiar el intervalo a 1 min y esperar                                                    | "Al día" se refresca cada minuto (la hora del próximo ciclo cambia).                                                                                |
| S10 | **Borrar token** → confirmar                                                              | El widget vuelve a **Sin configurar** y sin PRs.                                                                                                    |
| S11 | Revocar el token en Bitbucket y pulsar **Actualizar**                                     | **Token inválido o vencido**; no reintenta solo hasta guardar otro.                                                                                 |
| S12 | Reaparición: **Quitar** un PR donde se es revisor (confirmar) y que el autor pida cambios | Vuelve a aparecer. Anotar si **comentar** en el PR también lo hace reaparecer (B5 del Hito 3: depende de si Bitbucket actualiza `participated_on`). |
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

| #   | Prueba                                                            | Esperado                                                                                                                           |
| --- | ----------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| M1  | Iniciar la app                                                    | El widget aparece arriba a la derecha del monitor principal, debajo de la barra de menús. Fondo transparente fuera de los paneles. |
| M2  | Modo **Fondo**: mover otra ventana encima                         | La otra ventana tapa al widget.                                                                                                    |
| M3  | Modo **Fondo**: hacer clic en el widget y después en otra ventana | El widget no queda por encima.                                                                                                     |
| M4  | Cambiar de escritorio (Spaces)                                    | El widget aparece en todos los escritorios.                                                                                        |
| M5  | Mission Control y "Mostrar escritorio" (gesto o F11)              | Anotar el comportamiento.                                                                                                          |
| M6  | Cambiar a **Siempre encima** y volver a **Fondo**                 | Igual que W5 y W6.                                                                                                                 |
| M7  | **Quitar** en un PR                                               | Igual que W7.                                                                                                                      |
| M8  | Pantalla externa con distinta escala                              | El widget queda en la esquina del monitor principal.                                                                               |
| M9  | Ícono en el Dock                                                  | En el Hito 1 **sí** aparece (se oculta en el Hito 5, junto con el ícono en la barra de menús).                                     |
