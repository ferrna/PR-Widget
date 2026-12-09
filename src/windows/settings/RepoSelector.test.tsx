import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import type { RepoOption } from '../../ipc/bindings/RepoOption';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
import { settingsView } from '../../test/fixtures';
import { RepoSelector } from './RepoSelector';

afterEach(() => {
  cleanup();
  clearMocks();
});

function repo(slug: string, workspace = 'acme', n = 1): RepoOption {
  return {
    uuid: `{00000000-0000-4000-8000-0000000000${String(n).padStart(2, '0')}}`,
    workspace,
    slug,
    name: slug,
    fullName: `${workspace}/${slug}`,
  };
}

const WEB = repo('web', 'acme', 1);

/** La sección con la configuración en estado, como en la ventana. */
function Harness({ initial }: { initial: SettingsView }) {
  const [settings, setSettings] = useState(initial);
  return <RepoSelector settings={settings} onSettingsChange={setSettings} />;
}

type Search = { workspace: string; query: string; page: number };

function mockBackend(
  search: (args: Search) => unknown,
  update: (args: unknown) => unknown = () => null,
) {
  mockIPC((cmd, args) => {
    if (cmd === 'list_workspaces') {
      return [
        { uuid: '{w1}', slug: 'acme' },
        { uuid: '{w2}', slug: 'otro' },
      ];
    }
    if (cmd === 'search_repositories') return search(args as Search);
    if (cmd === 'update_settings') return update(args);
    return null;
  });
}

describe('RepoSelector', () => {
  it('lista los repos del primer workspace y sigue uno', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockBackend(
      () => ({ values: [WEB], page: 1, hasNext: false, size: 1 }),
      (args) => {
        updates.push(args);
        return settingsView({ watchedRepos: [{ ...WEB }] });
      },
    );
    render(<Harness initial={settingsView()} />);

    await user.click(await screen.findByRole('checkbox', { name: 'acme/web' }));

    expect(updates).toEqual([
      {
        patch: {
          watchedRepos: [{ workspace: 'acme', slug: 'web', uuid: WEB.uuid, fullName: 'acme/web' }],
        },
      },
    ]);
    expect(await screen.findByRole('checkbox', { name: 'acme/web' })).toBeChecked();
    expect(screen.getByRole('heading', { name: /\(1\/50\)/ })).toBeInTheDocument();
  });

  it('no deja cambiar la lista mientras se guarda', async () => {
    const user = userEvent.setup();
    let resolveUpdate: (value: unknown) => void = () => {};
    mockBackend(
      () => ({ values: [WEB], page: 1, hasNext: false, size: 1 }),
      () =>
        new Promise((resolve) => {
          resolveUpdate = resolve;
        }),
    );
    render(<Harness initial={settingsView()} />);

    await user.click(await screen.findByRole('checkbox', { name: 'acme/web' }));

    expect(screen.getByRole('checkbox', { name: 'acme/web' })).toBeDisabled();
    resolveUpdate(settingsView({ watchedRepos: [{ ...WEB }] }));
    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'acme/web' })).toBeEnabled();
    });
  });

  it('al cambiar de workspace limpia los resultados y lista los del nuevo', async () => {
    const user = userEvent.setup();
    const searches: Search[] = [];
    mockBackend((args) => {
      searches.push(args);
      const values = args.workspace === 'acme' ? [WEB] : [repo('api', 'otro', 2)];
      return { values, page: 1, hasNext: false, size: 1 };
    });
    render(<Harness initial={settingsView()} />);
    await screen.findByRole('checkbox', { name: 'acme/web' });

    await user.selectOptions(screen.getByLabelText('Workspace'), 'otro');

    expect(await screen.findByRole('checkbox', { name: 'otro/api' })).toBeInTheDocument();
    expect(screen.queryByRole('checkbox', { name: 'acme/web' })).not.toBeInTheDocument();
    expect(searches).toEqual([
      { workspace: 'acme', query: '', page: 1 },
      { workspace: 'otro', query: '', page: 1 },
    ]);
  });

  it('busca por nombre y carga más páginas', async () => {
    const user = userEvent.setup();
    const searches: Search[] = [];
    mockBackend((args) => {
      searches.push(args);
      if (args.page === 1) {
        return { values: [repo('web-a', 'acme', 1)], page: 1, hasNext: true, size: 2 };
      }
      return { values: [repo('web-b', 'acme', 2)], page: 2, hasNext: false, size: 2 };
    });
    render(<Harness initial={settingsView()} />);
    await screen.findByRole('checkbox', { name: 'acme/web-a' });

    await user.type(screen.getByLabelText('Buscar por nombre'), ' web ');
    await user.click(screen.getByRole('button', { name: 'Buscar' }));
    await user.click(await screen.findByRole('button', { name: 'Cargar más' }));

    const results = screen.getByRole('list', { name: 'Resultados' });
    expect(
      await within(results).findByRole('checkbox', { name: 'acme/web-b' }),
    ).toBeInTheDocument();
    expect(within(results).getByRole('checkbox', { name: 'acme/web-a' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Cargar más' })).not.toBeInTheDocument();
    expect(searches.slice(1)).toEqual([
      { workspace: 'acme', query: 'web', page: 1 },
      { workspace: 'acme', query: 'web', page: 2 },
    ]);
  });

  it('en el máximo no deja seguir otro repo', async () => {
    mockBackend(() => ({ values: [WEB], page: 1, hasNext: false, size: 1 }));
    render(
      <Harness
        initial={settingsView({
          maxWatchedRepos: 1,
          watchedRepos: [{ ...repo('api', 'acme', 2) }],
        })}
      />,
    );

    expect(await screen.findByRole('checkbox', { name: 'acme/web' })).toBeDisabled();
    expect(screen.getByText(/Se alcanzó el máximo de 1 repositorios/)).toBeInTheDocument();
  });

  it('muestra la cuota estimada y advierte cerca del límite', async () => {
    mockBackend(() => ({ values: [], page: 1, hasNext: false, size: 0 }));
    render(
      <Harness
        initial={settingsView({
          pollIntervalMinutes: 1,
          quota: {
            requestsPerHour: 1020,
            workspaces: 1,
            workspacesKnown: false,
            repos: 16,
            level: 'over',
            warnAbove: 600,
            hourlyLimit: 1000,
          },
        })}
      />,
    );

    expect(await screen.findByText('Sin resultados.')).toBeInTheDocument();
    expect(screen.getByText('≈ 1.020 consultas por hora')).toBeInTheDocument();
    expect(screen.getByText(/1 workspace \(aprox\.\) \+ 16 repos, cada 1 min/)).toBeInTheDocument();
    expect(screen.getByText(/Supera el límite/)).toBeInTheDocument();
  });
});
