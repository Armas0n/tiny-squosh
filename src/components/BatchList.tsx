import { createMemo, createSignal, For, Show } from 'solid-js';
import { active, bytes, formatName, saving, statusLabel } from '../format';
import type { ImageResult } from '../types';
import { AssetImage } from './AssetImage';
import { Icon } from './Icon';

export function BatchList(props: {
  images: ImageResult[];
  selected: Set<string>;
  focusedId: string | null;
  onFocus: (id: string) => void;
  onSelect: (ids: Set<string>) => void;
  onRemove: (images: ImageResult[]) => void;
  onDownload: (images: ImageResult[], zip: boolean) => void;
  onRetry: (ids: string[]) => void;
  onCancel: (ids: string[]) => void;
}) {
  const [filter, setFilter] = createSignal<'all' | 'ready' | 'attention'>('all');
  const visible = createMemo(() =>
    props.images.filter(
      (image) =>
        filter() === 'all' ||
        (filter() === 'ready' ? image.status === 'ready' : ['failed', 'cancelled'].includes(image.status)),
    ),
  );
  const selected = createMemo(() => props.images.filter((image) => props.selected.has(image.id)));
  const allSelected = createMemo(
    () => visible().length > 0 && visible().every((image) => props.selected.has(image.id)),
  );
  function toggle(image: ImageResult) {
    const next = new Set(props.selected);
    if (next.has(image.id)) next.delete(image.id);
    else next.add(image.id);
    props.onSelect(next);
  }
  function toggleAll() {
    const next = new Set(props.selected);
    for (const image of visible()) {
      if (allSelected()) next.delete(image.id);
      else next.add(image.id);
    }
    props.onSelect(next);
  }

  return (
    <section class="batch-panel" aria-label="Image batch">
      <div class="batch-heading">
        <div class="section-label">
          <h2>Your images</h2>
          <span class="count-badge">{props.images.length}</span>
        </div>
        <div class="list-filters" role="group" aria-label="Filter images">
          <button aria-pressed={filter() === 'all'} onClick={() => setFilter('all')}>
            All
          </button>
          <button aria-pressed={filter() === 'ready'} onClick={() => setFilter('ready')}>
            Ready
          </button>
          <button aria-pressed={filter() === 'attention'} onClick={() => setFilter('attention')}>
            Needs attention
          </button>
        </div>
      </div>
      <div class="table-head file-grid">
        <label class="checkbox-wrap">
          <input
            type="checkbox"
            aria-label="Select all visible images"
            checked={allSelected()}
            onChange={toggleAll}
          />
        </label>
        <span>File</span>
        <span class="column-original">Original</span>
        <span class="column-output">Optimized</span>
        <span class="column-savings">Saved</span>
        <span class="sr-only">Actions</span>
      </div>
      <ul class="image-list" aria-label="Images">
        <For each={visible()}>
          {(image) => (
            <li
              classList={{
                'image-row': true,
                'file-grid': true,
                focused: props.focusedId === image.id,
                failed: image.status === 'failed',
              }}
              data-testid="image-row"
              data-image-id={image.id}
              data-state={image.status}
              data-revision={image.revision}
              onClick={(event) => {
                if (event.target instanceof Element && !event.target.closest('button, input, label')) {
                  props.onFocus(image.id);
                }
              }}
            >
              <label class="checkbox-wrap">
                <input
                  type="checkbox"
                  aria-label={`Select ${image.originalName}`}
                  checked={props.selected.has(image.id)}
                  onChange={() => toggle(image)}
                />
              </label>
              <div class="file-identity">
                <button
                  class="thumb-button"
                  aria-label={`Inspect ${image.originalName}`}
                  onClick={() => props.onFocus(image.id)}
                >
                  <Show
                    when={image.sourceFormat}
                    fallback={
                      <span class="image-placeholder">
                        <Icon name={image.status === 'failed' ? 'warning' : 'image'} size={20} />
                      </span>
                    }
                  >
                    <AssetImage id={image.id} variant="thumbnail" revision={image.revision} />
                  </Show>
                </button>
                <div class="file-details">
                  <button class="filename" title={image.originalName} onClick={() => props.onFocus(image.id)}>
                    {image.originalName}
                  </button>
                  <div class="file-meta">
                    <span>
                      {image.sourceFormat && formatName(image.sourceFormat)}
                      <Show when={image.outputFormat && image.outputFormat !== image.sourceFormat}>
                        <Icon name="arrow" size={11} />
                        {formatName(image.outputFormat)}
                      </Show>
                    </span>
                    <Show when={image.sourceWidth}>
                      <span class="dimension">
                        {image.sourceWidth} × {image.sourceHeight}
                      </span>
                    </Show>
                    <span classList={{ 'file-status': true, [image.status]: true }}>
                      <Show
                        when={active(image)}
                        fallback={
                          <Icon
                            name={
                              image.status === 'ready'
                                ? 'check'
                                : image.status === 'failed'
                                  ? 'warning'
                                  : 'pause'
                            }
                            size={12}
                          />
                        }
                      >
                        <span class="tiny-spinner" />
                      </Show>
                      {statusLabel(image)}
                    </span>
                  </div>
                  <Show when={image.error}>
                    <p class="row-error">{image.error}</p>
                  </Show>
                  <div class="mobile-size">
                    {bytes(image.sourceBytes)} <Icon name="arrow" size={11} /> {bytes(image.outputBytes)}
                  </div>
                </div>
              </div>
              <span class="file-bytes column-original">
                {bytes(image.sourceBytes)}
                <Show when={image.sourceWidth}>
                  <small>
                    {image.sourceWidth} × {image.sourceHeight}
                  </small>
                </Show>
              </span>
              <span class="file-bytes column-output">
                {bytes(image.outputBytes)}
                <Show
                  when={
                    image.outputWidth &&
                    (image.outputWidth !== image.sourceWidth || image.outputHeight !== image.sourceHeight)
                  }
                >
                  <small>
                    {image.outputWidth} × {image.outputHeight}
                  </small>
                </Show>
              </span>
              <span
                classList={{
                  'row-savings': true,
                  'column-savings': true,
                  growth: image.outputBytes !== null && image.outputBytes > image.sourceBytes,
                }}
              >
                {image.outputBytes !== null
                  ? `${saving(image.sourceBytes, image.outputBytes) >= 0 ? '−' : '+'}${Math.abs(saving(image.sourceBytes, image.outputBytes))}%`
                  : '—'}
              </span>
              <div class="row-actions">
                <Show
                  when={image.status === 'ready'}
                  fallback={
                    <Show when={!active(image)}>
                      <button
                        class="icon-button"
                        title="Retry image"
                        aria-label={`Retry ${image.originalName}`}
                        onClick={() => props.onRetry([image.id])}
                      >
                        <Icon name="retry" size={16} />
                      </button>
                    </Show>
                  }
                >
                  <button
                    class="icon-button"
                    title="Save image"
                    aria-label={`Save ${image.originalName}`}
                    onClick={() => props.onDownload([image], false)}
                  >
                    <Icon name="download" size={16} />
                  </button>
                </Show>
                <button
                  class="icon-button remove-button"
                  title="Remove image"
                  aria-label={`Remove ${image.originalName}`}
                  onClick={() => props.onRemove([image])}
                >
                  <Icon name="close" size={15} />
                </button>
              </div>
            </li>
          )}
        </For>
      </ul>
      <Show when={!visible().length}>
        <div class="filter-empty">
          No images in this view.{' '}
          <button class="text-button" onClick={() => setFilter('all')}>
            Show all files
          </button>
        </div>
      </Show>
      <Show when={selected().length}>
        <div class="batch-footer">
          <span>
            {selected().length} selected
            <Show when={selected().length}>
              <button class="text-button subdued" onClick={() => props.onSelect(new Set())}>
                Deselect
              </button>
            </Show>
          </span>
          <div class="batch-footer-actions">
            <Show when={selected().some(active)}>
              <button
                class="text-button"
                onClick={() =>
                  props.onCancel(
                    selected()
                      .filter(active)
                      .map((image) => image.id),
                  )
                }
              >
                <Icon name="pause" size={14} />
                Cancel selected
              </button>
            </Show>
            <Show when={selected().length}>
              <button class="text-button subdued" onClick={() => props.onRemove(selected())}>
                <Icon name="trash" size={14} />
                Remove
              </button>
            </Show>
          </div>
        </div>
      </Show>
    </section>
  );
}
