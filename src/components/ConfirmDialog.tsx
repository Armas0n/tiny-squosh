import { createSignal, onCleanup, onMount } from 'solid-js';
import { errorMessage } from '../api';
import type { Confirmation } from '../types';
import { Icon } from './Icon';

export function ConfirmDialog(props: { confirmation: Confirmation; onClose: () => void }) {
  let dialog!: HTMLDialogElement;
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal('');
  const previous = document.activeElement;
  onMount(() => dialog.showModal());
  onCleanup(() => {
    if (previous instanceof HTMLElement && previous.isConnected) previous.focus();
  });
  async function confirm() {
    setBusy(true);
    setError('');
    try {
      await props.confirmation.action();
      props.onClose();
    } catch (error) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  return (
    <dialog
      ref={dialog}
      class="confirm-dialog"
      aria-labelledby="confirm-title"
      aria-describedby="confirm-description"
      onCancel={(event) => {
        if (busy()) event.preventDefault();
        else props.onClose();
      }}
    >
      <div classList={{ 'dialog-symbol': true, danger: props.confirmation.destructive }}>
        <Icon name={props.confirmation.destructive ? 'trash' : 'shrink'} size={24} />
      </div>
      <h2 id="confirm-title">{props.confirmation.title}</h2>
      <p id="confirm-description">{props.confirmation.description}</p>
      <p role="alert" class="field-error">
        {error()}
      </p>
      <div class="dialog-actions">
        <button class="button secondary" autofocus onClick={props.onClose} disabled={busy()}>
          Cancel
        </button>
        <button
          classList={{
            button: true,
            primary: !props.confirmation.destructive,
            destructive: props.confirmation.destructive,
          }}
          onClick={() => void confirm()}
          disabled={busy()}
        >
          {busy() ? 'Working…' : props.confirmation.label}
        </button>
      </div>
    </dialog>
  );
}
