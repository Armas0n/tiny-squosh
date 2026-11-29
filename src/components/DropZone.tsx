import { Show } from 'solid-js';
import { Icon } from './Icon';

export function DropZone(props: {
  busy: boolean;
  dragging: boolean;
  compact: boolean;
  onChoose: () => void;
  onSample: () => void;
  onDrop: (files: File[]) => void;
  onDrag: (value: boolean) => void;
}) {
  return (
    <section
      classList={{ dropzone: true, compact: props.compact, dragging: props.dragging, importing: props.busy }}
      aria-label="Add images"
      aria-busy={props.busy}
      onDragOver={(event) => {
        event.preventDefault();
        if (event.dataTransfer?.types.includes('Files')) props.onDrag(true);
      }}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node)) props.onDrag(false);
      }}
      onDrop={(event) => {
        event.preventDefault();
        props.onDrag(false);
        const files = Array.from(event.dataTransfer?.files ?? []);
        if (files.length) props.onDrop(files);
      }}
    >
      <Show
        when={!props.compact}
        fallback={
          <div class="compact-import">
            <span>
              <Icon name="upload" size={20} />
              {props.dragging ? 'Release to add files' : 'Drop more images here'}
            </span>
            <button class="button secondary" disabled={props.busy} onClick={props.onChoose}>
              <Icon name="plus" />
              Choose images
            </button>
          </div>
        }
      >
        <div class="import-stage" data-enter>
          <div class="import-copy">
            <div class="import-symbol" aria-hidden="true">
              <Icon name="upload" size={26} />
            </div>
            <h1>
              {props.busy ? (
                <>
                  Adding <em>images.</em>
                </>
              ) : props.dragging ? (
                <>
                  Release to <em>compress.</em>
                </>
              ) : (
                <>
                  Drop images <em>here.</em>
                </>
              )}
            </h1>
            <p>Compress JPEG, PNG and WebP files.</p>
            <div class="import-actions">
              <button class="button primary" onClick={props.onChoose} disabled={props.busy}>
                <Icon name="plus" />
                {props.busy ? 'Adding images…' : 'Choose images'}
              </button>
              <button class="sample-action" onClick={props.onSample} disabled={props.busy}>
                Try a sample batch <Icon name="arrow" size={17} />
              </button>
            </div>
          </div>
          <div class="print-board" aria-hidden="true">
            <div class="print-sheet">
              <img
                src="/alpine-study-880.webp"
                srcset="/alpine-study-480.webp 480w, /alpine-study-880.webp 880w, /alpine-study.jpg 1200w"
                sizes="(max-width: 520px) 60vw, (max-width: 740px) 52vw, (max-width: 900px) and (orientation: portrait) 52vw, (max-width: 1500px) 33vw, 480px"
                width="1200"
                height="800"
                alt=""
                draggable={false}
              />
            </div>
          </div>
        </div>
        <div class="import-limits">
          <span>
            <Icon name="image" size={16} /> Up to 100 images per batch
          </span>
          <span>32 MiB per image</span>
        </div>
      </Show>
    </section>
  );
}
