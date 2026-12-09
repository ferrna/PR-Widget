# Bug hunt: widget movible, bandeja y UI con estados (Hitos 5 y 6)

> Implementación: commit c97f011. Proxy: [plans/widget-ui-sistema-proxy.md](./widget-ui-sistema-proxy.md)

## Archivos revisados

Se leyeron completos los archivos de código de la implementación:

- **Rust:** `lib.rs`, `window.rs`, `tray.rs`, `commands.rs`, `settings.rs`, `tracker/view.rs`, `dto.rs`, `poller.rs` (`snapshot`) y `notify.rs` (`show_widget`).
- **Configuración y permisos:** `Cargo.toml`, `tauri.conf.json`, `build.rs` y `capabilities/widget.json`.
- **Frontend:** `WidgetApp.tsx`, `PrCardView.tsx`, `LayerControl.tsx`, `SummaryCounts.tsx`, `status.ts`, `icons.tsx`, `useContentHeight.ts`, `commands.ts`, `fixtures.ts`, `global.css` y los tests.
- **Generados y docs:** los bindings se generan, el logo es binario y la documentación no tiene lógica. En esos se verificó solo su coherencia con el código.

Las categorías que aplican a los cambios son lógica, edge cases, race conditions, UI/accesibilidad, integración y seguridad. Queries no aplica: no hay consultas nuevas a la API.

## Bugs

**[HIGH] B1 — `lib.rs` (`ScaleFactorChanged`): el primer arrastre desde la esquina a un monitor con otra escala vuelve a la esquina**

- **Qué pasa:** mientras se arrastra, el guardado espera 500 ms desde el último movimiento, así que la posición guardada sigue en `None` (anclado). Al cruzar a un monitor con otra escala, por ejemplo de una notebook al 150 % a un monitor externo al 100 %, llega `ScaleFactorChanged`. Con `None`, el código recalcula la esquina y mueve la ventana en medio del arrastre.
- **Por qué es problema:** es el caso común con dos monitores: el widget no se puede llevar al otro monitor en el primer intento.
- **Fix:** `PositionSaver::moving()` indica si hay un movimiento todavía sin procesar (contador `generation` contra `settled`). Durante un arrastre, `ScaleFactorChanged` usa `keep_reachable`. Test `el_guardado_espera_al_ultimo_movimiento`.

**[MEDIUM] B2 — `window.rs` / `commands.rs`: el alto no se reajusta al mover el widget**

- **Qué pasa:** el alto se recorta contra el borde inferior del área de trabajo solo cuando el frontend informa un alto nuevo. Si el widget se arrastra hacia abajo, la ventana conserva su alto y se extiende fuera de la pantalla. Las últimas tarjetas quedan inaccesibles, porque el scroll interno cree que todo entra.
- **Fix:** `report_content_height` guarda el último alto en `PositionSaver`, y al terminar cada movimiento se vuelve a llamar a `resize_to_content` con ese alto.

**[LOW] B3 — `WidgetApp.tsx`: `aria-label` en un `<span>` sin rol**

- **Qué pasa:** ARIA 1.2 no permite nombrar elementos genéricos, así que algunos lectores de pantalla ignoran ese `aria-label`.
- **Fix:** el número queda `aria-hidden` y al lado va un texto `visually-hidden` ("N pull requests"), igual que en los contadores.

**[LOW] B4 — `PrCardView.tsx`: `aria-controls` apunta a un id inexistente con la tarjeta colapsada**

- **Fix:** el atributo solo se pone cuando los detalles están en el DOM.

**[LOW] B5 — `useContentHeight.ts` sin tests**

- **Fix:** test con un `ResizeObserver` falso: padding sumado, redondeo hacia arriba, sin repetir el mismo alto y con el mínimo pedido.

**[LOW] B6 — `lib.rs` (instancia única): `set_focus` puede no recibir el foco — sin corregir**

- **Qué pasa:** cuando se abre una segunda instancia, la que tiene permiso de primer plano en Windows es esa, no la primera. `SetForegroundWindow` puede fallar, y entonces el widget sube (se le quita `always_on_bottom`) pero no recibe el foco. Sin `Focused(false)`, no vuelve a fijarse al fondo hasta el próximo ciclo de foco.
- **Por qué no se corrige ahora:** el widget igual queda debajo de las ventanas que se activen después, porque está en el orden normal. Se vuelve a fijar al fondo con el próximo clic. Se verifica en W20; si molesta, se puede reaplicar la capa con un temporizador.

**[LOW] B7 — `WidgetApp.tsx`: dos clics rápidos en Compactar con un error al guardar — sin corregir**

- **Qué pasa:** si el primer `set_compact` falla después del segundo clic, la reversión del primero puede dejar el estado de la interfaz distinto del guardado.
- **Por qué no se corrige:** hacen falta un error de disco y dos clics en menos de lo que tarda un guardado local. Además, se corrige al reiniciar, porque `get_compact` lee lo guardado.

**[INFO] B8 — Doble clic en el header**

- **Qué pasa:** el script de arrastre de Tauri invoca `internal_toggle_maximize`, y la capability no lo permite. La llamada falla en silencio (error en la consola de desarrollo) y la ventana no se maximiza, que es lo deseado.

**[INFO] B9 — Posición guardada en un monitor desconectado temporalmente**

- **Qué pasa:** al iniciar sin ese monitor, el widget va a la esquina y la posición guardada se reemplaza por "anclado". Al reconectar el monitor, no vuelve solo.
- **Por qué se deja:** es el comportamiento pedido (W16). Guardar varias posiciones por monitor queda como mejora futura.

## Seguridad

- **Comandos nuevos:** `report_content_height` acepta cualquier `f64` del widget. Los no finitos se tratan como el mínimo (test), y el alto se limita entre 48 px y el borde inferior del área de trabajo. `set_compact` y `get_compact` solo guardan un `bool`.
- **Permisos:** la capability del widget suma `core:window:allow-start-dragging`, que no da acceso a otras ventanas ni a datos. La de configuración no cambia.
- **Logs:** la bandeja y la posición registran solo códigos de error, sin coordenadas ni títulos.
- **Imágenes:** el logo es local (`img-src 'self'`) y no se cargan imágenes remotas.

## Resumen

| Severidad | Encontrados | Corregidos | Documentados |
| --------- | ----------: | ---------: | -----------: |
| High      |           1 |          1 |            0 |
| Medium    |           1 |          1 |            0 |
| Low       |           5 |          3 |            2 |
| Info      |           2 |          0 |            2 |
