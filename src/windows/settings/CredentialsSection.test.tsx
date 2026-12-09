import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { AccountInfo } from '../../ipc/bindings/AccountInfo';
import { NO_ACCOUNT, account } from '../../test/fixtures';
import { CredentialsSection } from './CredentialsSection';

afterEach(() => {
  cleanup();
  clearMocks();
});

type Call = { cmd: string; args: unknown };

function setup(
  current: AccountInfo,
  handler: (cmd: string, args: unknown) => unknown = () => null,
): {
  calls: Call[];
  onAccountChange: ReturnType<typeof vi.fn>;
  onExpiryChange: ReturnType<typeof vi.fn>;
} {
  const calls: Call[] = [];
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    return handler(cmd, args);
  });
  const onAccountChange = vi.fn();
  const onExpiryChange = vi.fn();
  render(
    <CredentialsSection
      account={current}
      onAccountChange={onAccountChange}
      onExpiryChange={onExpiryChange}
    />,
  );
  return { calls, onAccountChange, onExpiryChange };
}

describe('CredentialsSection', () => {
  it('guarda el token y lo borra del campo', async () => {
    const user = userEvent.setup();
    const { calls, onAccountChange } = setup(NO_ACCOUNT, (cmd) =>
      cmd === 'save_credentials' ? { account: account(), writeScopes: [] } : null,
    );
    const input = screen.getByLabelText('API token (scopes de solo lectura)');

    await user.type(input, 'token-de-prueba');
    await user.click(screen.getByRole('button', { name: 'Guardar token' }));

    expect(await screen.findByText('Token guardado para Ana Pérez.')).toBeInTheDocument();
    expect(input).toHaveValue('');
    expect(onAccountChange).toHaveBeenCalledWith(account());
    expect(calls).toContainEqual({
      cmd: 'save_credentials',
      args: { token: 'token-de-prueba', expiresOn: null },
    });
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
  });

  it('avisa si el token tiene permisos de escritura', async () => {
    const user = userEvent.setup();
    setup(NO_ACCOUNT, (cmd) =>
      cmd === 'save_credentials'
        ? { account: account(), writeScopes: ['write:repository:bitbucket'] }
        : null,
    );

    await user.type(screen.getByLabelText('API token (scopes de solo lectura)'), 'x');
    await user.click(screen.getByRole('button', { name: 'Guardar token' }));

    expect(await screen.findByRole('status')).toHaveTextContent(
      'El token tiene permisos que la app no usa (write:repository:bitbucket).',
    );
  });

  it('muestra el error si Bitbucket rechaza el token', async () => {
    const user = userEvent.setup();
    setup(NO_ACCOUNT, (cmd) => {
      if (cmd === 'save_credentials') {
        throw { code: 'missing_scopes', message: 'al token le faltan permisos' };
      }
      return null;
    });

    await user.type(screen.getByLabelText('API token (scopes de solo lectura)'), 'x');
    await user.click(screen.getByRole('button', { name: 'Guardar token' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('al token le faltan permisos');
  });

  it('indica los 4 permisos que necesita el token', () => {
    setup(NO_ACCOUNT);

    const input = screen.getByLabelText('API token (scopes de solo lectura)');
    const hint = document.getElementById(input.getAttribute('aria-describedby') ?? '');
    expect(hint).not.toBeNull();
    const scopes = Array.from(hint?.querySelectorAll('code') ?? [], (code) => code.textContent);
    expect(scopes).toEqual([
      'read:user:bitbucket',
      'read:workspace:bitbucket',
      'read:repository:bitbucket',
      'read:pullrequest:bitbucket',
    ]);
  });

  it('avisa que el token vence pronto', () => {
    setup(account({ tokenExpiresOn: '2027-06-30', tokenExpiresInDays: 5 }));

    expect(screen.getByRole('status')).toHaveTextContent(
      'El token vence en 5 días (30/06/2027). Conviene crear un token nuevo y guardarlo acá.',
    );
  });

  it('sin fecha de vencimiento explica para qué sirve', () => {
    setup(account());

    expect(
      screen.getByText('Sin fecha de vencimiento: con la fecha, la app avisa 14 días antes.'),
    ).toBeInTheDocument();
  });

  it('cambia el vencimiento sin volver a pegar el token', async () => {
    const user = userEvent.setup();
    const updated = account({ tokenExpiresOn: '2027-07-15', tokenExpiresInDays: 200 });
    const { calls, onExpiryChange, onAccountChange } = setup(
      account({ tokenExpiresOn: '2027-06-30', tokenExpiresInDays: 185 }),
      (cmd) => (cmd === 'set_token_expiry' ? updated : null),
    );
    const save = screen.getByRole('button', { name: 'Guardar fecha' });
    expect(save).toBeDisabled();

    const input = screen.getByLabelText('Vencimiento del token guardado');
    await user.clear(input);
    await user.type(input, '2027-07-15');
    await user.click(save);

    expect(calls).toContainEqual({ cmd: 'set_token_expiry', args: { expiresOn: '2027-07-15' } });
    expect(onExpiryChange).toHaveBeenCalledWith(updated);
    expect(onAccountChange).not.toHaveBeenCalled();
  });

  it('borra el token solo después de confirmar', async () => {
    const user = userEvent.setup();
    const { calls, onAccountChange } = setup(account());

    await user.click(screen.getByRole('button', { name: 'Borrar token' }));
    expect(calls.map((call) => call.cmd)).not.toContain('clear_credentials');
    await user.click(screen.getByRole('button', { name: 'Borrar' }));

    expect(await screen.findByText('Token borrado.')).toBeInTheDocument();
    expect(onAccountChange).toHaveBeenCalledWith(NO_ACCOUNT);
  });
});
