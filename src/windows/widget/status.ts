import type { BuildSummary } from '../../ipc/bindings/BuildSummary';
import type { CardStatus } from '../../ipc/bindings/CardStatus';
import type { SnapshotSummary } from '../../ipc/bindings/SnapshotSummary';

/** Color de un estado. Siempre va acompañado de texto: el color solo no alcanza. */
export type Tone = 'green' | 'yellow' | 'orange' | 'red' | 'gray';

/** Texto y color del chip de estado de cada tarjeta (el estado lo decide Rust). */
export const STATUS: Record<CardStatus, { label: string; tone: Tone }> = {
  closed: { label: 'Rechazado', tone: 'gray' },
  draft: { label: 'Borrador', tone: 'gray' },
  changes_requested: { label: 'Piden cambios', tone: 'red' },
  approved: { label: 'Aprobado', tone: 'green' },
  awaiting_approval: { label: 'Esperando aprobación', tone: 'yellow' },
  approved_by_me: { label: 'Aprobaste', tone: 'green' },
  changes_requested_by_me: { label: 'Pediste cambios', tone: 'gray' },
  needs_my_review: { label: 'Te toca revisar', tone: 'orange' },
};

/** Contadores del modo compacto, en el orden en que se muestran. */
export const SUMMARY_COUNTERS: ReadonlyArray<{
  field: Exclude<keyof SnapshotSummary, 'total'>;
  tone: Tone;
  label: string;
}> = [
  { field: 'approved', tone: 'green', label: 'aprobados' },
  { field: 'awaitingApproval', tone: 'yellow', label: 'esperando aprobación' },
  { field: 'toReview', tone: 'orange', label: 'por revisar' },
  { field: 'changesRequested', tone: 'red', label: 'con cambios pedidos' },
];

/** Texto del resumen de builds (`null`: sin builds). */
export const BUILD_LABEL: Record<BuildSummary, string | null> = {
  NONE: null,
  SUCCESSFUL: 'Build OK',
  FAILED: 'Build fallido',
  INPROGRESS: 'Build en curso',
  STOPPED: 'Build detenido',
};
