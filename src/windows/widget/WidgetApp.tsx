import { useEffect, useRef, useState } from 'react';
import logo from '../../assets/logo.png';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { CompactIcon, ExpandIcon, RefreshIcon, SettingsIcon } from '../../components/icons';
import { useContentHeight } from '../../hooks/useContentHeight';
import { useSnapshot } from '../../hooks/useSnapshot';
import type { PrCard } from '../../ipc/bindings/PrCard';
import type { Snapshot } from '../../ipc/bindings/Snapshot';
import type { SyncPhase } from '../../ipc/bindings/SyncPhase';
import {
  errorMessage,
  getCompact,
  openPr,
  openSettings,
  refreshNow,
  removePr,
  setCollapsed,
  setCompact,
} from '../../ipc/commands';
import { expiryNotice } from '../tokenExpiry';
import { LayerControl } from './LayerControl';
import { PrCardView } from './PrCardView';
import { SummaryCounts } from './SummaryCounts';

/** Padding de `.widget` (arriba + abajo), que queda fuera del contenido medido. */
const WIDGET_PADDING = 24;
/** Alto mínimo mientras el diálogo de confirmación está abierto, para que entre. */
const DIALOG_MIN_HEIGHT = 260;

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

/**
 * Widget: header que se arrastra para moverlo (logo, total y acciones), y debajo las
 * tarjetas y la capa de la ventana. En modo compacto queda solo el header, con los
 * contadores por color.
 */
export function WidgetApp() {
  const { snapshot, error } = useSnapshot();
  const [compact, setCompactState] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [toRemove, setToRemove] = useState<PrCard | null>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  useContentHeight(contentRef, WIDGET_PADDING, toRemove ? DIALOG_MIN_HEIGHT : 0);

  useEffect(() => {
    let cancelled = false;
    getCompact()
      .then((value) => {
        if (!cancelled) {
          setCompactState(value);
        }
      })
      .catch(() => {
        // Si no se puede leer, queda expandido (el modo por defecto).
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function run(action: () => Promise<void>, fallback: string) {
    setActionError(null);
    try {
      await action();
    } catch (err) {
      setActionError(errorMessage(err, fallback));
    }
  }

  async function toggleCompact() {
    const next = !compact;
    setCompactState(next);
    setActionError(null);
    try {
      await setCompact(next);
    } catch (err) {
      setCompactState(!next);
      setActionError(errorMessage(err, 'No se pudo cambiar el modo del widget.'));
    }
  }

  const shownError = actionError ?? error;
  const total = snapshot ? snapshot.summary.total : null;
  // Aviso de vencimiento del token: desde 14 días antes (también en modo compacto).
  const expiry = snapshot ? expiryNotice(snapshot.tokenExpiresInDays, null) : null;
  return (
    <main className={compact ? 'widget widget--compact' : 'widget'}>
      <div ref={contentRef} className="widget__content">
        <header
          className="widget__header"
          data-tauri-drag-region="deep"
          title="Arrastrar para mover"
        >
          <img
            className="widget__logo"
            src={logo}
            alt=""
            width={20}
            height={20}
            draggable={false}
          />
          <h1 className={compact ? 'visually-hidden' : 'widget__title'}>PR Widget</h1>
          <span
            className="widget__total"
            title={total === null ? undefined : `${total} pull requests`}
          >
            <span aria-hidden="true">{total ?? '–'}</span>
            <span className="visually-hidden">
              {total === null ? 'Cargando pull requests' : `${total} pull requests`}
            </span>
          </span>
          {compact && snapshot && <SummaryCounts summary={snapshot.summary} />}
          <span className="widget__spacer" />
          {!compact && (
            <>
              <button
                type="button"
                className="icon-button"
                aria-label="Actualizar"
                title="Actualizar"
                onClick={() => void run(refreshNow, 'No se pudo pedir la actualización.')}
              >
                <RefreshIcon />
              </button>
              <button
                type="button"
                className="icon-button"
                aria-label="Configuración"
                title="Configuración"
                onClick={() => void run(openSettings, 'No se pudo abrir la configuración.')}
              >
                <SettingsIcon />
              </button>
            </>
          )}
          <button
            type="button"
            className="icon-button"
            aria-label={compact ? 'Expandir widget' : 'Compactar widget'}
            title={compact ? 'Expandir' : 'Compactar'}
            onClick={() => void toggleCompact()}
          >
            {compact ? <ExpandIcon /> : <CompactIcon />}
          </button>
        </header>

        {expiry && expiry.tone !== 'ok' && (
          <div className={`panel banner banner--${expiry.tone}`} role="status">
            <span>{expiry.text}</span>
            <button
              type="button"
              className="link-button"
              onClick={() => void run(openSettings, 'No se pudo abrir la configuración.')}
            >
              Renovarlo
            </button>
          </div>
        )}

        {shownError && (
          <p role="alert" className="panel panel__error">
            {shownError}
          </p>
        )}

        {!compact && (
          <>
            <section className="panel" aria-label="Pull requests">
              <p className="panel__status" aria-live="polite">
                {snapshot ? statusText(snapshot) : 'Cargando…'}
              </p>
              {snapshot && snapshot.cards.length === 0 && (
                <p className="panel__hint">No hay PRs para mostrar.</p>
              )}
              {snapshot && snapshot.cards.length > 0 && (
                <ul className="pr-list">
                  {snapshot.cards.map((card) => (
                    <li key={card.key}>
                      <PrCardView
                        card={card}
                        onOpen={() => void run(() => openPr(card.key), 'No se pudo abrir el PR.')}
                        onToggleCollapsed={() =>
                          void run(
                            () => setCollapsed(card.key, !card.collapsed),
                            'No se pudo colapsar la tarjeta.',
                          )
                        }
                        onRemove={() => setToRemove(card)}
                      />
                    </li>
                  ))}
                </ul>
              )}
            </section>
            <LayerControl />
          </>
        )}
      </div>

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
    </main>
  );
}
