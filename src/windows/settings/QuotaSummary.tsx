import type { QuotaEstimate } from '../../ipc/bindings/QuotaEstimate';

/** `1000` → `1.000`. */
function thousands(value: number): string {
  return String(value).replace(/\B(?=(\d{3})+(?!\d))/g, '.');
}

function count(value: number, singular: string, plural: string): string {
  return `${value} ${value === 1 ? singular : plural}`;
}

const TONE = { ok: 'ok', high: 'warning', over: 'danger' } as const;

type QuotaSummaryProps = {
  quota: QuotaEstimate;
  intervalMinutes: number;
};

/** Consultas por hora estimadas (las calcula Rust) y qué hacer si son demasiadas. */
export function QuotaSummary({ quota, intervalMinutes }: QuotaSummaryProps) {
  const workspaces = count(quota.workspaces, 'workspace', 'workspaces');
  return (
    <div className={`quota quota--${TONE[quota.level]}`} aria-live="polite">
      <p className="quota__value">≈ {thousands(quota.requestsPerHour)} consultas por hora</p>
      <p className="quota__detail">
        {workspaces}
        {quota.workspacesKnown ? '' : ' (aprox.)'} + {count(quota.repos, 'repo', 'repos')}, cada{' '}
        {intervalMinutes} min, más algunas de builds. Bitbucket permite{' '}
        {thousands(quota.hourlyLimit)} por hora, compartidas con otras herramientas de la cuenta.
      </p>
      {quota.level === 'high' && (
        <p className="quota__advice">
          Cerca del límite (más de {thousands(quota.warnAbove)}): conviene seguir menos repos o
          actualizar con menos frecuencia.
        </p>
      )}
      {quota.level === 'over' && (
        <p className="quota__advice">
          Supera el límite: Bitbucket va a rechazar consultas. Hay que seguir menos repos o
          actualizar con menos frecuencia.
        </p>
      )}
    </div>
  );
}
