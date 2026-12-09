//! Estimación de la cuota de la API de Bitbucket: 1.000 consultas por hora por usuario,
//! compartidas con otras herramientas que use la misma cuenta. Con un token personal
//! Bitbucket no informa el consumo (no llegan las cabeceras `X-RateLimit-*`), así que la
//! app lo estima.
//!
//! Cada ciclo consulta una vez cada workspace (mis PRs) y cada repo seguido (soy
//! revisor). Los builds y los PRs que desaparecen suman consultas ocasionales que la
//! estimación no cuenta.

use serde::Serialize;
use ts_rs::TS;

/// Consultas por hora que permite Bitbucket.
pub const HOURLY_LIMIT: u32 = 1000;
/// Por encima de esto se advierte: deja margen para otras herramientas y los builds.
pub const WARN_ABOVE: u32 = 600;

/// Qué tan cerca del límite queda la estimación.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum QuotaLevel {
    /// Hasta [`WARN_ABOVE`].
    Ok,
    /// Entre [`WARN_ABOVE`] y [`HOURLY_LIMIT`].
    High,
    /// Más que [`HOURLY_LIMIT`]: Bitbucket va a responder 429.
    Over,
}

/// Consultas por hora estimadas con la configuración actual.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuotaEstimate {
    /// Consultas por hora (sin las ocasionales de builds).
    pub requests_per_hour: u32,
    /// Workspaces de la cuenta (cada uno es una consulta por ciclo).
    pub workspaces: u32,
    /// `false` si todavía no se conoce cuántos workspaces hay (se asume 1).
    pub workspaces_known: bool,
    /// Repos seguidos como revisor.
    pub repos: u32,
    /// Nivel respecto de los umbrales.
    pub level: QuotaLevel,
    /// Umbral de advertencia ([`WARN_ABOVE`]).
    pub warn_above: u32,
    /// Límite de Bitbucket ([`HOURLY_LIMIT`]).
    pub hourly_limit: u32,
}

/// Estima las consultas por hora: `(workspaces + repos) × ciclos por hora`. Sin el
/// número de workspaces (antes del primer ciclo), se asume 1.
pub fn estimate(workspaces: Option<u32>, repos: usize, interval_minutes: u32) -> QuotaEstimate {
    let known = workspaces.is_some();
    let workspaces = workspaces.unwrap_or(1);
    let repos = u32::try_from(repos).unwrap_or(u32::MAX);
    let cycles_per_hour = 60_u32.div_ceil(interval_minutes.max(1));
    let requests_per_hour = workspaces
        .saturating_add(repos)
        .saturating_mul(cycles_per_hour);
    let level = if requests_per_hour > HOURLY_LIMIT {
        QuotaLevel::Over
    } else if requests_per_hour > WARN_ABOVE {
        QuotaLevel::High
    } else {
        QuotaLevel::Ok
    };
    QuotaEstimate {
        requests_per_hour,
        workspaces,
        workspaces_known: known,
        repos,
        level,
        warn_above: WARN_ABOVE,
        hourly_limit: HOURLY_LIMIT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ejemplo_de_la_documentacion() {
        // 2 workspaces + 10 repos, cada 2 min: 12 × 30 = 360.
        let estimate = estimate(Some(2), 10, 2);

        assert_eq!(estimate.requests_per_hour, 360);
        assert_eq!(estimate.level, QuotaLevel::Ok);
        assert!(estimate.workspaces_known);
    }

    #[test]
    fn sin_workspaces_conocidos_asume_uno() {
        let estimate = estimate(None, 4, 5);

        assert_eq!(estimate.workspaces, 1);
        assert!(!estimate.workspaces_known);
        assert_eq!(estimate.requests_per_hour, 60);
    }

    #[test]
    fn niveles_en_los_umbrales() {
        // Cada 1 min: (1 + repos) × 60.
        assert_eq!(estimate(Some(10), 0, 1).level, QuotaLevel::Ok); // 600
        assert_eq!(estimate(Some(1), 10, 1).level, QuotaLevel::High); // 660
        assert_eq!(estimate(Some(1), 15, 1).level, QuotaLevel::High); // 960
        assert_eq!(estimate(Some(1), 16, 1).level, QuotaLevel::Over); // 1020
    }

    #[test]
    fn no_desborda_ni_divide_por_cero() {
        assert_eq!(
            estimate(Some(u32::MAX), usize::MAX, 0).requests_per_hour,
            u32::MAX
        );
    }
}
