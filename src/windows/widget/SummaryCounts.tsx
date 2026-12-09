import type { SnapshotSummary } from '../../ipc/bindings/SnapshotSummary';
import { SUMMARY_COUNTERS } from './status';

/**
 * Contadores por color del modo compacto. Los que están en cero no se muestran. Cada uno
 * tiene su texto completo para lectores de pantalla y como tooltip.
 */
export function SummaryCounts({ summary }: { summary: SnapshotSummary }) {
  const shown = SUMMARY_COUNTERS.filter(({ field }) => summary[field] > 0);
  if (shown.length === 0) {
    return null;
  }
  return (
    <ul className="summary" aria-label="Resumen por estado">
      {shown.map(({ field, tone, label }) => {
        const text = `${summary[field]} ${label}`;
        return (
          <li key={field} className={`summary__item tone-${tone}`} title={text}>
            <span className="summary__dot" aria-hidden="true" />
            <span aria-hidden="true">{summary[field]}</span>
            <span className="visually-hidden">{text}</span>
          </li>
        );
      })}
    </ul>
  );
}
