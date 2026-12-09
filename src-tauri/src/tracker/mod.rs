//! Dominio de las tarjetas: qué PRs se muestran, cuáles están colapsados u ocultos, cuándo
//! reaparece uno quitado y qué eventos se emiten. Todo es puro salvo [`store`].
//!
//! - [`model`]: estado persistido (`TrackerState`), eventos y acciones del usuario.
//! - [`reconcile`]: aplica lo que trajo el poller sobre el estado anterior (tabla de reglas).
//! - [`view`]: convierte el estado en las tarjetas que ve el frontend.
//! - [`store`]: `tracker.json` (carga tolerante, escritura atómica).

pub mod model;
pub mod reconcile;
pub mod store;
pub mod view;
