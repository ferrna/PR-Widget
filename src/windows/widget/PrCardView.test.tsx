import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CardStatus } from '../../ipc/bindings/CardStatus';
import { card } from '../../test/fixtures';
import { PrCardView } from './PrCardView';

afterEach(cleanup);

function renderCard(overrides: Parameters<typeof card>[0] = {}) {
  const handlers = { onOpen: vi.fn(), onToggleCollapsed: vi.fn(), onRemove: vi.fn() };
  render(<PrCardView card={card(overrides)} {...handlers} />);
  return handlers;
}

describe('PrCardView', () => {
  it.each<[CardStatus, string, string]>([
    ['needs_my_review', 'Te toca revisar', 'tone-orange'],
    ['approved_by_me', 'Aprobaste', 'tone-green'],
    ['changes_requested_by_me', 'Pediste cambios', 'tone-gray'],
    ['approved', 'Aprobado', 'tone-green'],
    ['awaiting_approval', 'Esperando aprobación', 'tone-yellow'],
    ['changes_requested', 'Piden cambios', 'tone-red'],
    ['draft', 'Borrador', 'tone-gray'],
    ['closed', 'Rechazado', 'tone-gray'],
  ])('estado %s: texto "%s" y color %s', (status, label, tone) => {
    renderCard({ status });

    expect(screen.getByText(label)).toBeInTheDocument();
    expect(screen.getByRole('article', { name: 'Agrega login' })).toHaveClass(tone);
  });

  it('muestra los detalles: autor, rol, aprobaciones, build y pedidos de cambios', () => {
    renderCard({
      roles: ['author', 'reviewer'],
      approvals: { approved: 1, reviewers: 2 },
      build: 'FAILED',
      commentCount: 3,
      changesRequestedBy: ['Carla Ruiz'],
    });

    expect(screen.getByText('acme/web #1')).toBeInTheDocument();
    expect(screen.getByText('Ana Pérez · Autor y Revisor')).toBeInTheDocument();
    expect(
      screen.getByText('1/2 aprobaciones · Build fallido · 3 comentarios'),
    ).toBeInTheDocument();
    expect(screen.getByText('Piden cambios: Carla Ruiz')).toBeInTheDocument();
  });

  it('colapsada oculta los detalles y ofrece mostrarlos', () => {
    const handlers = renderCard({ collapsed: true });

    expect(screen.queryByText(/aprobaciones/)).not.toBeInTheDocument();
    const toggle = screen.getByRole('button', { name: 'Mostrar detalles de Agrega login' });
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    toggle.click();
    expect(handlers.onToggleCollapsed).toHaveBeenCalledOnce();
  });

  it('el título abre el PR y la cruz pide quitarlo', () => {
    const handlers = renderCard();

    screen.getByRole('button', { name: 'Agrega login' }).click();
    screen.getByRole('button', { name: 'Quitar Agrega login' }).click();

    expect(handlers.onOpen).toHaveBeenCalledOnce();
    expect(handlers.onRemove).toHaveBeenCalledOnce();
  });
});
