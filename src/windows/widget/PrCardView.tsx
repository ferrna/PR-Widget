import type { PrCard } from '../../ipc/bindings/PrCard';
import { ChevronIcon, CloseIcon } from '../../components/icons';
import { BUILD_LABEL, STATUS } from './status';

type PrCardViewProps = {
  card: PrCard;
  onOpen: () => void;
  onToggleCollapsed: () => void;
  onRemove: () => void;
};

function roleText(card: PrCard): string {
  return card.roles.map((role) => (role === 'author' ? 'Autor' : 'Revisor')).join(' y ');
}

/**
 * Tarjeta de un PR: chip de estado (color + texto), repo, título (abre el PR), y los
 * detalles si no está colapsada. Colapsar y quitar son botones con nombre accesible.
 */
export function PrCardView({ card, onOpen, onToggleCollapsed, onRemove }: PrCardViewProps) {
  const status = STATUS[card.status];
  const build = BUILD_LABEL[card.build];
  const detailsId = `pr-details-${card.key}`;
  return (
    <article className={`pr-card tone-${status.tone}`} aria-label={card.title}>
      <div className="pr-card__top">
        <span className="chip">
          <span className="chip__dot" aria-hidden="true" />
          {status.label}
        </span>
        <span className="pr-card__repo" title={card.repoFullName}>
          {card.repoFullName} #{card.id}
        </span>
        <button
          type="button"
          className="icon-button"
          aria-label={
            card.collapsed
              ? `Mostrar detalles de ${card.title}`
              : `Ocultar detalles de ${card.title}`
          }
          aria-expanded={!card.collapsed}
          aria-controls={card.collapsed ? undefined : detailsId}
          title={card.collapsed ? 'Mostrar detalles' : 'Ocultar detalles'}
          onClick={onToggleCollapsed}
        >
          <ChevronIcon open={!card.collapsed} />
        </button>
        <button
          type="button"
          className="icon-button"
          aria-label={`Quitar ${card.title}`}
          title="Quitar"
          onClick={onRemove}
        >
          <CloseIcon />
        </button>
      </div>
      <button type="button" className="pr-card__title" title={card.title} onClick={onOpen}>
        {card.title}
      </button>
      {!card.collapsed && (
        <div id={detailsId} className="pr-card__details">
          <span className="avatar" aria-hidden="true">
            {card.authorInitials}
          </span>
          <span className="pr-card__meta">
            {card.authorName} · {roleText(card)}
            {card.draft && ' · Borrador'}
          </span>
          <span className="pr-card__meta">
            {card.approvals.approved}/{card.approvals.reviewers} aprobaciones
            {build && ` · ${build}`}
            {card.commentCount > 0 && ` · ${card.commentCount} comentarios`}
            {card.taskCount > 0 && ` · ${card.taskCount} tareas`}
          </span>
          {card.changesRequestedBy.length > 0 && (
            <span className="pr-card__meta">
              Piden cambios: {card.changesRequestedBy.join(', ')}
            </span>
          )}
        </div>
      )}
    </article>
  );
}
