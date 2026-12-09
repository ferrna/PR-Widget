import { useState } from 'react';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { useSnapshot } from '../../hooks/useSnapshot';
import type { PrCard } from '../../ipc/bindings/PrCard';
import type { Snapshot } from '../../ipc/bindings/Snapshot';
import type { SyncPhase } from '../../ipc/bindings/SyncPhase';
import { errorMessage, openPr, openSettings, refreshNow, removePr } from '../../ipc/commands';

const PHASE_LABEL: Record<SyncPhase, string> = {
  unconfigured: 'Sin configurar',
  syncing: 'Sincronizando…',
  idle: 'Al día',
  offline: 'Sin conexión',
  rate_limited: 'Límite de la API alcanzado',
  unauthorized: 'Token inválido o vencido',
  error: 'Error al sincronizar',
};

function statusText({ sync }: Snapshot): string {
  const label = PHASE_LABEL[sync.phase];
  return sync.message ? `${label}. ${sync.message}` : label;
}

function cardMeta(card: PrCard): string {
  const roles = card.roles.map((role) => (role === 'author' ? 'Autor' : 'Revisor')).join(' y ');
  const closed = card.state === 'OPEN' ? '' : ' · Rechazado';
  return `${card.repoFullName} · ${roles}${closed}`;
}

/**
 * Vista provisoria del Hito 4: muestra el snapshot real que llega de Rust para
 * verificar el poller de punta a punta. Las tarjetas definitivas llegan en el Hito 6.
 */
export function SnapshotPanel() {
  const { snapshot, error } = useSnapshot();
  const [actionError, setActionError] = useState<string | null>(null);
  const [toRemove, setToRemove] = useState<PrCard | null>(null);

  async function run(action: () => Promise<void>, fallback: string) {
    setActionError(null);
    try {
      await action();
    } catch (err) {
      setActionError(errorMessage(err, fallback));
    }
  }

  const shownError = actionError ?? error;
  return (
    <section className="panel" aria-labelledby="prs-title">
      <h2 id="prs-title" className="panel__title">
        Pull requests{snapshot ? ` (${snapshot.cards.length})` : ''}
      </h2>
      <p className="panel__status" aria-live="polite">
        {snapshot ? statusText(snapshot) : 'Cargando…'}
      </p>
      <div className="panel__actions">
        <button
          type="button"
          className="button"
          onClick={() => void run(refreshNow, 'No se pudo pedir la actualización.')}
        >
          Actualizar
        </button>
        <button
          type="button"
          className="button"
          onClick={() => void run(openSettings, 'No se pudo abrir la configuración.')}
        >
          Configuración
        </button>
      </div>
      {shownError && (
        <p role="alert" className="panel__error">
          {shownError}
        </p>
      )}
      {snapshot && snapshot.cards.length > 0 && (
        <ul className="pr-list">
          {snapshot.cards.map((card) => (
            <li key={card.key} className="pr-list__item">
              <button
                type="button"
                className="pr-list__link"
                title={card.title}
                onClick={() => void run(() => openPr(card.key), 'No se pudo abrir el PR.')}
              >
                {card.title}
              </button>
              <span className="pr-list__meta">{cardMeta(card)}</span>
              <button
                type="button"
                className="pr-list__remove"
                aria-label={`Quitar ${card.title}`}
                onClick={() => setToRemove(card)}
              >
                Quitar
              </button>
            </li>
          ))}
        </ul>
      )}
      <ConfirmDialog
        open={toRemove !== null}
        title="¿Quitar este PR del escritorio?"
        description={
          toRemove?.state === 'OPEN'
            ? 'Vuelve a aparecer si piden cambios.'
            : 'El PR ya está cerrado: no vuelve a aparecer.'
        }
        confirmLabel="Quitar"
        onConfirm={() => {
          const key = toRemove?.key;
          setToRemove(null);
          if (key) {
            void run(() => removePr(key), 'No se pudo quitar el PR.');
          }
        }}
        onCancel={() => setToRemove(null)}
      />
    </section>
  );
}
