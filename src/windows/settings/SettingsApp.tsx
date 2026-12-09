import { type FormEvent, useEffect, useId, useState } from 'react';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import type { AccountInfo } from '../../ipc/bindings/AccountInfo';
import type { NotificationPrefs } from '../../ipc/bindings/NotificationPrefs';
import type { RepoOption } from '../../ipc/bindings/RepoOption';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
import type { WatchedRepo } from '../../ipc/bindings/WatchedRepo';
import type { WorkspaceOption } from '../../ipc/bindings/WorkspaceOption';
import {
  clearCredentials,
  errorMessage,
  getAccount,
  getSettings,
  listWorkspaces,
  saveCredentials,
  searchRepositories,
  updateSettings,
} from '../../ipc/commands';
import { onSettingsUpdated } from '../../ipc/events';

/**
 * Ventana de configuración provisoria del Hito 4: lo justo para cargar el token y elegir
 * repositorios y verificar el poller de punta a punta. La definitiva llega en el Hito 7
 * (estimación de cuota, aviso de vencimiento, preferencias).
 */
export function SettingsApp() {
  const [account, setAccount] = useState<AccountInfo | null>(null);
  const [settings, setSettings] = useState<SettingsView | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Cambia con cada token guardado o borrado: la sección de repos se vuelve a montar y
  // no muestra workspaces de la cuenta anterior.
  const [accountRevision, setAccountRevision] = useState(0);

  useEffect(() => {
    let cancelled = false;
    let receivedEvent = false;
    let unlisten: (() => void) | undefined;

    async function load() {
      try {
        const stop = await onSettingsUpdated((next) => {
          if (!cancelled) {
            receivedEvent = true;
            setSettings(next);
            void getAccount().then((info) => !cancelled && setAccount(info));
          }
        });
        if (cancelled) {
          stop();
          return;
        }
        unlisten = stop;
        const [info, view] = await Promise.all([getAccount(), getSettings()]);
        if (!cancelled) {
          setAccount(info);
          // Un evento que llegó antes trae una configuración más nueva.
          if (!receivedEvent) {
            setSettings(view);
          }
        }
      } catch (err) {
        if (!cancelled) {
          setError(errorMessage(err, 'No se pudo leer la configuración.'));
        }
      }
    }

    void load();
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  return (
    <main className="settings">
      <h1 className="widget__title">Configuración (provisoria)</h1>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
      <CredentialsSection
        account={account}
        onAccountChange={(next) => {
          setAccount(next);
          setAccountRevision((revision) => revision + 1);
        }}
      />
      {account?.configured && settings && (
        <ReposSection key={accountRevision} settings={settings} onSettingsChange={setSettings} />
      )}
      {settings && <IntervalSection settings={settings} onSettingsChange={setSettings} />}
      {settings && <NotificationsSection settings={settings} onSettingsChange={setSettings} />}
    </main>
  );
}

type CredentialsSectionProps = {
  account: AccountInfo | null;
  onAccountChange: (account: AccountInfo) => void;
};

/** Permisos que necesita el token (ver docs/arquitectura.md, "Scopes mínimos"). */
const TOKEN_SCOPES = [
  'read:user:bitbucket',
  'read:workspace:bitbucket',
  'read:repository:bitbucket',
  'read:pullrequest:bitbucket',
] as const;

function CredentialsSection({ account, onAccountChange }: CredentialsSectionProps) {
  const tokenId = useId();
  const expiresId = useId();
  const scopesId = useId();
  const [token, setToken] = useState('');
  const [expiresOn, setExpiresOn] = useState('');
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);

  async function save(event: FormEvent) {
    event.preventDefault();
    setPending(true);
    setError(null);
    setMessage(null);
    try {
      const info = await saveCredentials(token, expiresOn || null);
      // El token no queda en el estado de la interfaz más de lo necesario.
      setToken('');
      onAccountChange(info);
      setMessage(`Token guardado para ${info.displayName ?? 'la cuenta'}.`);
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar el token.'));
    } finally {
      setPending(false);
    }
  }

  async function clear() {
    setConfirmOpen(false);
    setError(null);
    setMessage(null);
    try {
      await clearCredentials();
      onAccountChange({ configured: false, displayName: null, tokenExpiresOn: null });
      setMessage('Token borrado.');
    } catch (err) {
      setError(errorMessage(err, 'No se pudo borrar el token.'));
    }
  }

  return (
    <section className="panel" aria-labelledby="credentials-title">
      <h2 id="credentials-title" className="panel__title">
        Token de Bitbucket
      </h2>
      <p className="panel__status">
        {account?.configured
          ? `Cuenta: ${account.displayName ?? 'sin nombre'}${
              account.tokenExpiresOn ? ` · vence el ${account.tokenExpiresOn}` : ''
            }`
          : 'Sin token configurado.'}
      </p>
      <form onSubmit={(event) => void save(event)}>
        <div className="field">
          <label htmlFor={tokenId}>API token (scopes de solo lectura)</label>
          <input
            id={tokenId}
            className="field__input"
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={token}
            aria-describedby={scopesId}
            onChange={(event) => setToken(event.target.value)}
          />
          <div id={scopesId} className="field__hint">
            Se crea en la cuenta de Atlassian: Security → “Create API token with scopes”, app
            Bitbucket. Dale estos 4 permisos (todos de solo lectura):
            <ul className="scopes">
              {TOKEN_SCOPES.map((scope) => (
                <li key={scope}>
                  <code>{scope}</code>
                </li>
              ))}
            </ul>
          </div>
        </div>
        <div className="field">
          <label htmlFor={expiresId}>Vencimiento (opcional)</label>
          <input
            id={expiresId}
            className="field__input"
            type="date"
            value={expiresOn}
            onChange={(event) => setExpiresOn(event.target.value)}
          />
        </div>
        <div className="panel__actions">
          <button type="submit" className="button" disabled={pending || token.trim() === ''}>
            {pending ? 'Verificando…' : 'Guardar token'}
          </button>
          {account?.configured && (
            <button type="button" className="button" onClick={() => setConfirmOpen(true)}>
              Borrar token
            </button>
          )}
        </div>
      </form>
      <p className="panel__hint" aria-live="polite">
        {message}
      </p>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
      <ConfirmDialog
        open={confirmOpen}
        title="¿Borrar el token?"
        description="Se borra del llavero del sistema y el widget deja de mostrar PRs hasta que se cargue otro."
        confirmLabel="Borrar"
        onConfirm={() => void clear()}
        onCancel={() => setConfirmOpen(false)}
      />
    </section>
  );
}

type SettingsSectionProps = {
  settings: SettingsView;
  onSettingsChange: (settings: SettingsView) => void;
};

function toWatched(repo: RepoOption): WatchedRepo {
  return { workspace: repo.workspace, slug: repo.slug, uuid: repo.uuid, fullName: repo.fullName };
}

function ReposSection({ settings, onSettingsChange }: SettingsSectionProps) {
  const workspaceId = useId();
  const queryId = useId();
  const [workspaces, setWorkspaces] = useState<WorkspaceOption[]>([]);
  const [workspace, setWorkspace] = useState('');
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<RepoOption[] | null>(null);
  const [pending, setPending] = useState(false);
  // Mientras se guarda la lista no se puede cambiar otra vez: el cambio siguiente se
  // calcularía sobre la lista vieja y pisaría al anterior.
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    listWorkspaces()
      .then((list) => {
        if (!cancelled) {
          setWorkspaces(list);
          setWorkspace((current) => current || (list[0]?.slug ?? ''));
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(errorMessage(err, 'No se pudieron listar los workspaces.'));
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function search(event: FormEvent) {
    event.preventDefault();
    setPending(true);
    setError(null);
    try {
      const page = await searchRepositories(workspace, query, 1);
      setResults(page.values);
    } catch (err) {
      setError(errorMessage(err, 'No se pudo buscar.'));
    } finally {
      setPending(false);
    }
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
      {settings.watchedRepos.length > 0 && (
        <ul className="checklist">
          {settings.watchedRepos.map((repo) => (
            <li key={repo.uuid} className="checklist__option">
              <span>{repo.fullName}</span>
              <button
                type="button"
                className="button"
                disabled={saving}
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
      <form onSubmit={(event) => void search(event)}>
        <div className="field">
          <label htmlFor={workspaceId}>Workspace</label>
          <select
            id={workspaceId}
            className="field__input"
            value={workspace}
            onChange={(event) => setWorkspace(event.target.value)}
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
          {results.map((repo) => (
            <li key={repo.uuid}>
              <label className="checklist__option">
                <input
                  type="checkbox"
                  checked={watchedUuids.has(repo.uuid)}
                  disabled={saving}
                  onChange={(event) => toggle(repo, event.target.checked)}
                />
                {repo.fullName}
              </label>
            </li>
          ))}
        </ul>
      )}
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}

function IntervalSection({ settings, onSettingsChange }: SettingsSectionProps) {
  const intervalId = useId();
  const [error, setError] = useState<string | null>(null);

  async function change(minutes: number) {
    setError(null);
    try {
      onSettingsChange(await updateSettings({ pollIntervalMinutes: minutes }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar el intervalo.'));
    }
  }

  return (
    <section className="panel" aria-labelledby="interval-title">
      <h2 id="interval-title" className="panel__title">
        Sincronización
      </h2>
      <div className="field">
        <label htmlFor={intervalId}>Actualizar cada</label>
        <select
          id={intervalId}
          className="field__input"
          value={settings.pollIntervalMinutes}
          onChange={(event) => void change(Number(event.target.value))}
        >
          {settings.pollIntervals.map((minutes) => (
            <option key={minutes} value={minutes}>
              {minutes} min
            </option>
          ))}
        </select>
      </div>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}

const NOTIFICATION_KINDS: ReadonlyArray<{
  key: Exclude<keyof NotificationPrefs, 'enabled' | 'sound'>;
  label: string;
}> = [
  { key: 'reviewRequested', label: 'Me piden revisar un PR' },
  { key: 'changesRequested', label: 'Piden cambios en un PR mío' },
  { key: 'closed', label: 'Un PR mío se mergeó o se rechazó' },
];

function NotificationsSection({ settings, onSettingsChange }: SettingsSectionProps) {
  // Mientras se guarda no se puede cambiar otra cosa: el cambio siguiente se calcularía
  // sobre las preferencias viejas y pisaría al anterior.
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const prefs = settings.notifications;

  async function change(next: NotificationPrefs) {
    setError(null);
    setSaving(true);
    try {
      onSettingsChange(await updateSettings({ notifications: next }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudieron guardar las notificaciones.'));
    } finally {
      setSaving(false);
    }
  }

  return (
    <section className="panel" aria-labelledby="notifications-title">
      <h2 id="notifications-title" className="panel__title">
        Notificaciones
      </h2>
      <label className="checklist__option">
        <input
          type="checkbox"
          checked={prefs.enabled}
          disabled={saving}
          onChange={(event) => void change({ ...prefs, enabled: event.target.checked })}
        />
        Mostrar notificaciones del sistema
      </label>
      <ul className="checklist" aria-label="Tipos de notificación">
        {NOTIFICATION_KINDS.map(({ key, label }) => (
          <li key={key}>
            <label className="checklist__option">
              <input
                type="checkbox"
                checked={prefs[key]}
                disabled={saving || !prefs.enabled}
                onChange={(event) => void change({ ...prefs, [key]: event.target.checked })}
              />
              {label}
            </label>
          </li>
        ))}
      </ul>
      <label className="checklist__option">
        <input
          type="checkbox"
          checked={prefs.sound}
          disabled={saving || !prefs.enabled}
          onChange={(event) => void change({ ...prefs, sound: event.target.checked })}
        />
        Reproducir sonido
      </label>
      <p className="panel__hint">
        No se avisa lo que ya estaba al abrir la app. El sonido suena una vez por actualización (en
        Windows, el de "Detención crítica"). Windows y macOS pueden silenciarlas (No molestar /
        Concentración).
      </p>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}
