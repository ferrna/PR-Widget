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
| W7  | Modal de prueba (en ambos modos)                                                                                      | Recibe foco ("Cancelar" enfocado); Tab alterna entre botones; Esc cancela; "Quitar" muestra "Última acción: confirmado".                    |
| W8  | Escala 125 % y 150 % (Configuración → Pantalla), con la app abierta                                                   | El widget sigue pegado a la esquina superior derecha.                                                                                       |
| W9  | Dos monitores: cambiar cuál es el principal con la app abierta                                                        | Anotar si se reubica. El reposicionamiento periódico llega en el Hito 5; hoy solo reacciona a cambios de escala.                            |
| W10 | Barra de tareas arriba o a la derecha                                                                                 | El widget respeta el área de trabajo.                                                                                                       |
| W11 | Smart App Control (Seguridad de Windows → Control de aplicaciones y navegador)                                        | Anotar si está activado y si el instalador compilado localmente se ejecuta.                                                                 |
| W12 | Con el widget enfocado, Alt+F4; y clic derecho en la barra de tareas → "Cerrar ventana"                               | El widget no se cierra.                                                                                                                     |
| W13 | Cambiar a **Siempre encima**, cerrar la app (Administrador de tareas o Ctrl+C en `pnpm tauri dev`) y volver a abrirla | Arranca en **Siempre encima** (la capa se guarda en `%APPDATA%\io.github.ferrna.prwidget\settings.json`).                                   |

## macOS (requiere un compañero con Mac)

| #   | Prueba                                                            | Esperado                                                                                                                           |
| --- | ----------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| M1  | Iniciar la app                                                    | El widget aparece arriba a la derecha del monitor principal, debajo de la barra de menús. Fondo transparente fuera de los paneles. |
| M2  | Modo **Fondo**: mover otra ventana encima                         | La otra ventana tapa al widget.                                                                                                    |
| M3  | Modo **Fondo**: hacer clic en el widget y después en otra ventana | El widget no queda por encima.                                                                                                     |
| M4  | Cambiar de escritorio (Spaces)                                    | El widget aparece en todos los escritorios.                                                                                        |
| M5  | Mission Control y "Mostrar escritorio" (gesto o F11)              | Anotar el comportamiento.                                                                                                          |
| M6  | Cambiar a **Siempre encima** y volver a **Fondo**                 | Igual que W5 y W6.                                                                                                                 |
| M7  | Modal de prueba                                                   | Igual que W7.                                                                                                                      |
| M8  | Pantalla externa con distinta escala                              | El widget queda en la esquina del monitor principal.                                                                               |
| M9  | Ícono en el Dock                                                  | En el Hito 1 **sí** aparece (se oculta en el Hito 5, junto con el ícono en la barra de menús).                                     |
