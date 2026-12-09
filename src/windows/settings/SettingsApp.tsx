import { useEffect, useState } from 'react';
import type { AccountInfo } from '../../ipc/bindings/AccountInfo';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
import { errorMessage, getAccount, getSettings } from '../../ipc/commands';
import { onSettingsUpdated } from '../../ipc/events';
import { CredentialsSection } from './CredentialsSection';
import { GeneralSection } from './GeneralSection';
import { NotificationsSection } from './NotificationsSection';
import { RepoSelector } from './RepoSelector';

/**
 * Ventana de configuración: token, repositorios seguidos (con la cuota estimada),
 * preferencias generales y notificaciones. Cada sección guarda sus cambios en Rust, que
 * valida y avisa a las demás ventanas con `settings://updated`.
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
      <h1 className="settings__title">Configuración</h1>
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
        onExpiryChange={setAccount}
      />
      {account?.configured && settings && (
        <RepoSelector key={accountRevision} settings={settings} onSettingsChange={setSettings} />
      )}
      {settings && <GeneralSection settings={settings} onSettingsChange={setSettings} />}
      {settings && <NotificationsSection settings={settings} onSettingsChange={setSettings} />}
    </main>
  );
}
