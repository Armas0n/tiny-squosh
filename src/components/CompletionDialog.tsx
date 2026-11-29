import { For, onCleanup, onMount } from 'solid-js';
import { bytes } from '../format';
import type { ExportResult } from '../types';
import { Icon } from './Icon';

export function CompletionDialog(props: {
  exported: ExportResult;
  saved: boolean;
  onClose: () => void;
  onSave: () => void;
}) {
  let dialog!: HTMLDialogElement;
  const previous = document.activeElement;
  onMount(() => dialog.showModal());
  onCleanup(() => {
    if (previous instanceof HTMLElement && previous.isConnected) previous.focus();
  });
  return (
    <dialog
      ref={dialog}
      class="completion-dialog"
      aria-labelledby="completion-title"
      onCancel={props.onClose}
    >
      <div class="completion-art">
        <Icon name="check" size={28} />
      </div>
      <h2 id="completion-title">{props.saved ? 'Export complete' : 'Export ready'}</h2>
      <p>
        {props.exported.filenames.length} optimized{' '}
        {props.exported.filenames.length === 1 ? 'image' : 'images'} ready to use.
        {props.exported.excluded
          ? ` ${props.exported.excluded} failed or unfinished ${props.exported.excluded === 1 ? 'file was' : 'files were'} left out.`
          : ''}
      </p>
      <div class="export-summary">
        <Icon name={props.exported.filename.endsWith('.zip') ? 'archive' : 'image'} size={24} />
        <div>
          <strong>{props.exported.filename}</strong>
          <small>
            {bytes(props.exported.bytes)} · {props.exported.filenames.length}{' '}
            {props.exported.filenames.length === 1 ? 'file' : 'files'}
          </small>
        </div>
        <span class="status-chip">
          <Icon name="check" size={12} />
          {props.saved ? 'Exported' : 'Ready'}
        </span>
      </div>
      <details class="export-names" open>
        <summary>What’s included</summary>
        <ul>
          <For each={props.exported.filenames}>
            {(name) => (
              <li>
                <Icon name="image" size={14} />
                <span>{name}</span>
                <Icon name="check" size={13} />
              </li>
            )}
          </For>
        </ul>
      </details>
      <div class="dialog-actions">
        <button class="button secondary" onClick={props.onSave}>
          <Icon name="download" size={16} />
          Save again
        </button>
        <button class="button primary" autofocus onClick={props.onClose}>
          Back to workspace
        </button>
      </div>
    </dialog>
  );
}
