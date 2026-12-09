import { type FormEvent, useId, useState } from 'react';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import type { AccountInfo } from '../../ipc/bindings/AccountInfo';
import {
  clearCredentials,
  errorMessage,
  saveCredentials,
  setTokenExpiry,
} from '../../ipc/commands';
import { EXPIRY_WARNING_DAYS, expiryNotice } from '../tokenExpiry';
import { expiryRange } from './types';

/** Permisos que necesita el token (ver docs/arquitectura.md, "Scopes mínimos"). */
const TOKEN_SCOPES = [
  'read:user:bitbucket',
  'read:workspace:bitbucket',
  'read:repository:bitbucket',
  'read:pullrequest:bitbucket',
] as const;

type CredentialsSectionProps = {
  account: AccountInfo | null;
  /** Se guardó o se borró el token (puede ser otra cuenta). */
  onAccountChange: (account: AccountInfo) => void;
  /** Cambió solo el vencimiento. */
  onExpiryChange: (account: AccountInfo) => void;
};

/** Token de Bitbucket: cuenta, vencimiento y carga de un token nuevo. */
export function CredentialsSection({
  account,
  onAccountChange,
  onExpiryChange,
}: CredentialsSectionProps) {
  const tokenId = useId();
  const expiresId = useId();
  const scopesId = useId();
  const [token, setToken] = useState('');
  const [expiresOn, setExpiresOn] = useState('');
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [writeScopes, setWriteScopes] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const range = expiryRange();
  const configured = account?.configured === true;

  async function save(event: FormEvent) {
    event.preventDefault();
    setPending(true);
    setError(null);
    setMessage(null);
    setWriteScopes([]);
    try {
      const saved = await saveCredentials(token, expiresOn || null);
      // El token no queda en el estado de la interfaz más de lo necesario.
      setToken('');
      setExpiresOn('');
      onAccountChange(saved.account);
      setWriteScopes(saved.writeScopes);
      setMessage(`Token guardado para ${saved.account.displayName ?? 'la cuenta'}.`);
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
    setWriteScopes([]);
    try {
      await clearCredentials();
      onAccountChange({
        configured: false,
        displayName: null,
        tokenExpiresOn: null,
        tokenExpiresInDays: null,
      });
      setMessage('Token borrado.');
    } catch (err) {
      setError(errorMessage(err, 'No se pudo borrar el token.'));
    }
  }

  const notice = account ? expiryNotice(account.tokenExpiresInDays, account.tokenExpiresOn) : null;
  return (
    <section className="panel" aria-labelledby="credentials-title">
      <h2 id="credentials-title" className="panel__title">
        Token de Bitbucket
      </h2>
      <p className="panel__status">
        {configured ? `Cuenta: ${account.displayName ?? 'sin nombre'}.` : 'Sin token configurado.'}
      </p>
      {configured && notice && (
        <p
          className={`expiry expiry--${notice.tone}`}
          role={notice.tone === 'ok' ? undefined : 'status'}
        >
          {notice.text}
          {notice.tone !== 'ok' && ' Conviene crear un token nuevo y guardarlo acá.'}
        </p>
      )}
      {configured && !notice && (
        <p className="panel__hint">
          Sin fecha de vencimiento: con la fecha, la app avisa {EXPIRY_WARNING_DAYS} días antes.
        </p>
      )}
      {configured && (
        <ExpiryForm key={account.tokenExpiresOn ?? ''} account={account} onSaved={onExpiryChange} />
      )}

      <form className="panel__form" onSubmit={(event) => void save(event)}>
        <h3 className="panel__subtitle">
          {configured ? 'Reemplazar el token' : 'Cargar el token'}
        </h3>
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
            min={range.min}
            max={range.max}
            value={expiresOn}
            onChange={(event) => setExpiresOn(event.target.value)}
          />
          <span className="field__hint">El que se eligió al crear el token (máximo un año).</span>
        </div>
        <div className="panel__actions">
          <button type="submit" className="button" disabled={pending || token.trim() === ''}>
            {pending ? 'Verificando…' : 'Guardar token'}
          </button>
          {configured && (
            <button type="button" className="button" onClick={() => setConfirmOpen(true)}>
              Borrar token
            </button>
          )}
        </div>
      </form>
      <p className="panel__hint" aria-live="polite">
        {message}
      </p>
      {writeScopes.length > 0 && (
        <p className="panel__warning" role="status">
          El token tiene permisos que la app no usa ({writeScopes.join(', ')}). Conviene crear uno
          solo con los 4 de lectura.
        </p>
      )}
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

type ExpiryFormProps = {
  account: AccountInfo;
  onSaved: (account: AccountInfo) => void;
};

/** Cambia el vencimiento del token guardado sin volver a pegarlo. */
function ExpiryForm({ account, onSaved }: ExpiryFormProps) {
  const inputId = useId();
  const saved = account.tokenExpiresOn ?? '';
  const [value, setValue] = useState(saved);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setPending(true);
    setError(null);
    try {
      onSaved(await setTokenExpiry(value || null));
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar la fecha.'));
    } finally {
      setPending(false);
    }
  }

  return (
    <form className="panel__form inline-form" onSubmit={(event) => void submit(event)}>
      <div className="field">
        <label htmlFor={inputId}>Vencimiento del token guardado</label>
        <input
          id={inputId}
          className="field__input"
          type="date"
          max={expiryRange().max}
          value={value}
          onChange={(event) => setValue(event.target.value)}
        />
      </div>
      <button type="submit" className="button" disabled={pending || value === saved}>
        {pending ? 'Guardando…' : 'Guardar fecha'}
      </button>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </form>
  );
}
