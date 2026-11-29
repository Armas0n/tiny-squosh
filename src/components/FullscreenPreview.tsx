import { onCleanup, onMount } from 'solid-js';
import type { ImageResult, PreviewResult } from '../types';
import { ComparePreview } from './ComparePreview';
import { Icon } from './Icon';

export function FullscreenPreview(props: {
  image: ImageResult;
  preview: PreviewResult | null;
  pending: boolean;
  onClose: () => void;
}) {
  let dialog!: HTMLDialogElement;
  const previous = document.activeElement;
  onMount(() => dialog.showModal());
  onCleanup(() => {
    dialog.close();
    queueMicrotask(() => {
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true });
    });
  });

  return (
    <dialog
      ref={dialog}
      class="fullscreen-preview"
      aria-labelledby="fullscreen-title"
      onCancel={(event) => {
        event.preventDefault();
        props.onClose();
      }}
    >
      <header class="fullscreen-heading">
        <div>
          <h2 id="fullscreen-title">Full-screen preview</h2>
          <p title={props.image.originalName}>{props.image.originalName}</p>
        </div>
        <button class="button secondary" autofocus onClick={props.onClose}>
          <Icon name="close" size={18} />
          Close preview
        </button>
      </header>
      <ComparePreview image={props.image} preview={props.preview} pending={props.pending} fullscreen />
    </dialog>
  );
}
