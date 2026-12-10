import { type FormEvent, useCallback, useEffect, useId, useRef, useState } from 'react';
import type { RepoOption } from '../../ipc/bindings/RepoOption';
import type { WatchedRepo } from '../../ipc/bindings/WatchedRepo';
import type { WorkspaceOption } from '../../ipc/bindings/WorkspaceOption';
import {
  errorMessage,
  listWorkspaces,
  searchRepositories,
  updateSettings,
} from '../../ipc/commands';
import { QuotaSummary } from './QuotaSummary';
import type { SettingsSectionProps } from './types';

function toWatched(repo: RepoOption): WatchedRepo {
  return { workspace: repo.workspace, slug: repo.slug, uuid: repo.uuid, fullName: repo.fullName };
}

/** Última búsqueda que respondió: de ahí sigue "Cargar más". */
type Searched = { workspace: string; query: string; page: number; hasNext: boolean };

/**
 * Repositorios en los que se es revisor: los seguidos, el buscador (al elegir un
 * workspace se listan sus repos; "Buscar" filtra por nombre; "Cargar más" pagina) y la
 * cuota estimada.
 */
export function RepoSelector({ settings, onSettingsChange }: SettingsSectionProps) {
  const workspaceId = useId();
  const queryId = useId();
  const [workspaces, setWorkspaces] = useState<WorkspaceOption[]>([]);
  const [workspace, setWorkspace] = useState('');
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<RepoOption[] | null>(null);
  const [searched, setSearched] = useState<Searched | null>(null);
  const [pending, setPending] = useState(false);
  // Mientras se guarda la lista no se puede cambiar otra vez: el cambio siguiente se
  // calcularía sobre la lista vieja y pisaría al anterior.
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Solo vale la respuesta de la última búsqueda (cambiar de workspace rápido no mezcla
  // resultados).
  const request = useRef(0);

  const load = useCallback(async (target: string, text: string, page: number) => {
    const id = ++request.current;
    setPending(true);
    setError(null);
    if (page === 1) {
      setResults(null);
      setSearched(null);
    }
    try {
      const found = await searchRepositories(target, text, page);
      if (id !== request.current) {
        return;
      }
      setResults((previous) => {
        if (page === 1 || !previous) {
          return found.values;
        }
        const known = new Set(previous.map((repo) => repo.uuid));
        return [...previous, ...found.values.filter((repo) => !known.has(repo.uuid))];
      });
      setSearched({ workspace: target, query: text, page: found.page, hasNext: found.hasNext });
    } catch (err) {
      if (id === request.current) {
        setError(errorMessage(err, 'No se pudieron listar los repositorios.'));
      }
    } finally {
      if (id === request.current) {
        setPending(false);
      }
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    listWorkspaces()
      .then((list) => {
        if (cancelled) {
          return;
        }
        setWorkspaces(list);
        const first = list[0]?.slug;
        if (first) {
          setWorkspace(first);
          void load(first, '', 1);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(errorMessage(err, 'No se pudieron listar los workspaces.'));
        }
      });
    return () => {
      cancelled = true;
      // Una búsqueda en curso ya no actualiza nada.
      request.current += 1;
    };
  }, [load]);

  function changeWorkspace(next: string) {
    setWorkspace(next);
    void load(next, query.trim(), 1);
  }

  function search(event: FormEvent) {
    event.preventDefault();
    void load(workspace, query.trim(), 1);
  }

  async function save(watchedRepos: WatchedRepo[]) {
    setError(null);
    setSaving(true);
    try {
      onSettingsChange(await updateSettings({ watchedRepos }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar la lista de repositorios.'));
    } finally {
      setSaving(false);
    }
  }

  const watchedUuids = new Set(settings.watchedRepos.map((repo) => repo.uuid));
  const atCap = settings.watchedRepos.length >= settings.maxWatchedRepos;
  function toggle(repo: RepoOption, checked: boolean) {
    const others = settings.watchedRepos.filter((watched) => watched.uuid !== repo.uuid);
    void save(checked ? [...others, toWatched(repo)] : others);
  }

  return (
    <section className="panel" aria-labelledby="repos-title">
      <h2 id="repos-title" className="panel__title">
        Repositorios seguidos como revisor ({settings.watchedRepos.length}/
        {settings.maxWatchedRepos})
      </h2>
      <p className="panel__hint">
        Los PRs propios aparecen solos. Acá se eligen los repos en los que se es revisor.
      </p>
      <QuotaSummary quota={settings.quota} intervalMinutes={settings.pollIntervalMinutes} />
      {settings.watchedRepos.length > 0 && (
        <ul className="checklist" aria-label="Repositorios seguidos">
          {settings.watchedRepos.map((repo) => (
            <li key={repo.uuid} className="checklist__option checklist__option--row">
              <span>{repo.fullName}</span>
              <button
                type="button"
                className="button"
                disabled={saving}
                aria-label={`Dejar de seguir ${repo.fullName}`}
                onClick={() =>
                  void save(settings.watchedRepos.filter((watched) => watched.uuid !== repo.uuid))
                }
              >
                Dejar de seguir
              </button>
            </li>
          ))}
        </ul>
      )}
      {atCap && (
        <p className="panel__hint">
          Se alcanzó el máximo de {settings.maxWatchedRepos} repositorios: hay que dejar de seguir
          uno para agregar otro.
        </p>
      )}
      <form className="panel__form" onSubmit={search}>
        <div className="field">
          <label htmlFor={workspaceId}>Workspace</label>
          <select
            id={workspaceId}
            className="field__input"
            value={workspace}
            onChange={(event) => changeWorkspace(event.target.value)}
          >
            {workspaces.map((option) => (
              <option key={option.uuid} value={option.slug}>
                {option.slug}
              </option>
            ))}
          </select>
        </div>
        <div className="field">
          <label htmlFor={queryId}>Buscar por nombre</label>
          <input
            id={queryId}
            className="field__input"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>
        <button type="submit" className="button" disabled={pending || workspace === ''}>
          {pending ? 'Buscando…' : 'Buscar'}
        </button>
      </form>
      {results && (
        <ul className="checklist" aria-label="Resultados">
          {results.length === 0 && <li>Sin resultados.</li>}
          {results.map((repo) => {
            const watched = watchedUuids.has(repo.uuid);
            return (
              <li key={repo.uuid}>
                <label className="checklist__option">
                  <input
                    type="checkbox"
                    checked={watched}
                    disabled={saving || (!watched && atCap)}
                    onChange={(event) => toggle(repo, event.target.checked)}
                  />
                  {repo.fullName}
                </label>
              </li>
            );
          })}
        </ul>
      )}
      {searched?.hasNext && results && (
        <button
          type="button"
          className="button checklist__more"
          disabled={pending}
          onClick={() => void load(searched.workspace, searched.query, searched.page + 1)}
        >
          {pending ? 'Cargando…' : 'Cargar más'}
        </button>
      )}
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}
