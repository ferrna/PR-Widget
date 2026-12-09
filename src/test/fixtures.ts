import type { PrCard } from '../ipc/bindings/PrCard';
import type { SettingsView } from '../ipc/bindings/SettingsView';
import type { Snapshot } from '../ipc/bindings/Snapshot';

/** Datos inventados para los tests (nunca datos reales). */
export function card(overrides: Partial<PrCard> = {}): PrCard {
  return {
    key: '{00000000-0000-4000-8000-0000000000a1}#1',
    id: 1,
    repoFullName: 'acme/web',
    title: 'Agrega login',
    authorName: 'Ana Pérez',
    authorInitials: 'AP',
    roles: ['reviewer'],
    sourceBranch: 'feature/login',
    destinationBranch: 'main',
    draft: false,
    state: 'OPEN',
    status: 'needs_my_review',
    approvals: { approved: 0, reviewers: 1 },
    changesRequestedBy: [],
    build: 'NONE',
    commentCount: 0,
    taskCount: 0,
    updatedOn: '2026-12-09T12:00:00Z',
    collapsed: false,
    ...overrides,
  };
}

export function snapshot(overrides: Partial<Snapshot> = {}): Snapshot {
  return {
    cards: [card()],
    summary: { total: 1, approved: 0, awaitingApproval: 0, toReview: 1, changesRequested: 0 },
    sync: { phase: 'idle', lastSyncAt: null, nextSyncAt: null, message: null },
    tokenExpiresInDays: null,
    ...overrides,
  };
}

export function settingsView(overrides: Partial<SettingsView> = {}): SettingsView {
  return {
    layer: 'bottom',
    pollIntervalMinutes: 2,
    pollIntervals: [1, 2, 5, 10],
    watchedRepos: [],
    maxWatchedRepos: 50,
    notifications: {
      enabled: true,
      reviewRequested: true,
      changesRequested: true,
      closed: true,
      sound: true,
    },
    ...overrides,
  };
}
