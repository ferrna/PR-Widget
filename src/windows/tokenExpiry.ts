/** Días antes del vencimiento en que se empieza a avisar (`docs/arquitectura.md`). */
export const EXPIRY_WARNING_DAYS = 14;

/** Aviso sobre el vencimiento del token. `ok`: falta más que el umbral. */
export type ExpiryNotice = { tone: 'ok' | 'warning' | 'danger'; text: string };

/** `2027-06-30` → `30/06/2027`. Un texto con otro formato se devuelve tal cual. */
export function formatDate(iso: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
  return match ? `${match[3]}/${match[2]}/${match[1]}` : iso;
}

/**
 * Texto del vencimiento a partir de los días que faltan (los calcula Rust con la fecha
 * local). `date` (ISO) se agrega si se conoce. `null` si no hay fecha de vencimiento.
 */
export function expiryNotice(days: number | null, date: string | null): ExpiryNotice | null {
  if (days === null) {
    return null;
  }
  const on = date ? formatDate(date) : null;
  if (days < 0) {
    return { tone: 'danger', text: on ? `El token venció el ${on}.` : 'El token venció.' };
  }
  if (days === 0) {
    return { tone: 'danger', text: 'El token vence hoy.' };
  }
  const when = days === 1 ? 'mañana' : `en ${days} días`;
  if (days <= EXPIRY_WARNING_DAYS) {
    return { tone: 'warning', text: `El token vence ${when}${on ? ` (${on})` : ''}.` };
  }
  return { tone: 'ok', text: on ? `Vence el ${on} (${when}).` : `Vence ${when}.` };
}
