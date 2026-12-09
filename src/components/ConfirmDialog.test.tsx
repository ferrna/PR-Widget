import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { ConfirmDialog } from './ConfirmDialog';

function renderDialog(open: boolean) {
  const onConfirm = vi.fn();
  const onCancel = vi.fn();
  const view = render(
    <ConfirmDialog
      open={open}
      title="¿Quitar este PR?"
      description="Dejará de verse en el escritorio."
      confirmLabel="Quitar"
      onConfirm={onConfirm}
      onCancel={onCancel}
    />,
  );
  const dialog = view.container.querySelector('dialog');
  if (!dialog) {
    throw new Error('No se renderizó el <dialog>');
  }
  return { ...view, dialog, onConfirm, onCancel };
}

describe('ConfirmDialog', () => {
  it('cerrado no está abierto', () => {
    const { dialog } = renderDialog(false);

    expect(dialog.open).toBe(false);
  });

  it('abierto muestra título y descripción y enfoca Cancelar', () => {
    renderDialog(true);

    const dialog = screen.getByRole('dialog', { name: '¿Quitar este PR?' });
    expect(dialog).toHaveAccessibleDescription('Dejará de verse en el escritorio.');
    expect(screen.getByRole('button', { name: 'Cancelar' })).toHaveFocus();
  });

  it('Quitar llama a onConfirm', async () => {
    const user = userEvent.setup();
    const { onConfirm, onCancel } = renderDialog(true);

    await user.click(screen.getByRole('button', { name: 'Quitar' }));

    expect(onConfirm).toHaveBeenCalledTimes(1);
    expect(onCancel).not.toHaveBeenCalled();
  });

  it('Cancelar llama a onCancel', async () => {
    const user = userEvent.setup();
    const { onConfirm, onCancel } = renderDialog(true);

    await user.click(screen.getByRole('button', { name: 'Cancelar' }));

    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it('Esc (evento cancel) llama a onCancel y deja que el padre cierre', () => {
    const { dialog, onCancel } = renderDialog(true);

    const notPrevented = fireEvent(dialog, new Event('cancel', { cancelable: true }));

    expect(notPrevented).toBe(false);
    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(dialog.open).toBe(true);
  });

  it('al pasar open a false se cierra sin llamar a onCancel', () => {
    const { dialog, rerender, onConfirm, onCancel } = renderDialog(true);

    rerender(
      <ConfirmDialog
        open={false}
        title="¿Quitar este PR?"
        description="Dejará de verse en el escritorio."
        confirmLabel="Quitar"
        onConfirm={onConfirm}
        onCancel={onCancel}
      />,
    );

    expect(dialog.open).toBe(false);
    expect(onCancel).not.toHaveBeenCalled();
  });
});
