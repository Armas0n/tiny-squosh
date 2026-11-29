import { createSignal, For, onCleanup, onMount, Show } from 'solid-js';
import { bytes, formatName } from '../format';
import type { ImageResult, PreviewResult } from '../types';
import { AssetImage } from './AssetImage';
import { Icon } from './Icon';

export function ComparePreview(props: {
  image: ImageResult;
  preview: PreviewResult | null;
  pending: boolean;
  fullscreen?: boolean;
}) {
  let viewport!: HTMLDivElement;
  const [split, setSplit] = createSignal(50);
  const [zoom, setZoom] = createSignal(0);
  const [viewportSize, setViewportSize] = createSignal({ width: 0, height: 0 });
  const [panning, setPanning] = createSignal(false);
  let panStart = { x: 0, y: 0, left: 0, top: 0 };

  onMount(() => {
    if (!props.fullscreen) return;
    const observer = new ResizeObserver(() =>
      setViewportSize({ width: viewport.clientWidth, height: viewport.clientHeight }),
    );
    observer.observe(viewport);
    onCleanup(() => observer.disconnect());
  });

  function stageSize() {
    const width = props.image.sourceWidth ?? 300;
    const height = props.image.sourceHeight ?? 200;
    const size = viewportSize();
    const scale = zoom() || (props.fullscreen ? Math.min(size.width / width, size.height / height) : 0);
    return scale ? { width: `${width * scale}px`, height: `${height * scale}px` } : {};
  }

  function changeZoom(value: number) {
    setZoom(value);
    if (props.fullscreen) {
      queueMicrotask(() => {
        viewport.scrollTo(
          (viewport.scrollWidth - viewport.clientWidth) / 2,
          (viewport.scrollHeight - viewport.clientHeight) / 2,
        );
      });
    }
  }

  function startPan(event: PointerEvent) {
    if (!props.fullscreen || !zoom() || event.pointerType !== 'mouse' || event.button !== 0) return;
    event.preventDefault();
    panStart = { x: event.clientX, y: event.clientY, left: viewport.scrollLeft, top: viewport.scrollTop };
    viewport.setPointerCapture(event.pointerId);
    setPanning(true);
  }

  function movePan(event: PointerEvent) {
    if (panning() && viewport.hasPointerCapture(event.pointerId)) {
      viewport.scrollTo(
        panStart.left + panStart.x - event.clientX,
        panStart.top + panStart.y - event.clientY,
      );
    }
  }

  function moveSplit(event: PointerEvent & { currentTarget: HTMLSpanElement }) {
    if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
    const bounds = event.currentTarget.parentElement?.getBoundingClientRect();
    if (bounds?.width)
      setSplit(Math.round(Math.min(100, Math.max(0, ((event.clientX - bounds.left) / bounds.width) * 100))));
  }

  const splitInput = (className?: string) => (
    <input
      class={className}
      type="range"
      min="0"
      max="100"
      value={split()}
      aria-label="Before and after split"
      aria-valuetext={`${split()} percent original`}
      onInput={(event) => setSplit(event.currentTarget.valueAsNumber)}
    />
  );
  return (
    <div class="compare-block" classList={{ 'fullscreen-compare': props.fullscreen }}>
      <div class="compare-toolbar">
        <span>
          <Icon name="eye" size={14} />
          {props.fullscreen ? 'Drag to pan when zoomed' : 'Split preview'}
        </span>
        <div class="zoom-options" role="group" aria-label="Preview zoom">
          <For each={[0, 1, 2]}>
            {(value) => (
              <button aria-pressed={zoom() === value} onClick={() => changeZoom(value)}>
                {value ? `${value * 100}%` : 'Fit'}
              </button>
            )}
          </For>
        </div>
      </div>
      <div
        ref={viewport}
        class="compare-viewport"
        classList={{ zoomed: zoom() > 0, panning: panning() }}
        onPointerDown={startPan}
        onPointerMove={movePan}
        onLostPointerCapture={() => setPanning(false)}
      >
        <Show
          when={props.image.sourceFormat && props.image.status === 'ready'}
          fallback={
            <div class="preview-unavailable">
              <Icon name="image" size={36} />
              <span>
                {props.image.status === 'failed'
                  ? 'This image couldn’t be previewed.'
                  : props.image.status === 'cancelled'
                    ? 'Retry this image to preview it.'
                    : 'Your preview is on its way.'}
              </span>
            </div>
          }
        >
          <div class="compare-canvas">
            <div class="compare-stage" style={stageSize()}>
              <div class="compare-after" style={{ 'clip-path': `inset(0 0 0 ${split()}%)` }}>
                <AssetImage
                  id={props.image.id}
                  variant={props.preview ? 'preview' : 'output'}
                  previewKey={props.preview?.key}
                  revision={props.image.revision}
                  class="compare-image"
                  alt="Optimized image preview"
                />
              </div>
              <div class="compare-before" style={{ 'clip-path': `inset(0 ${100 - split()}% 0 0)` }}>
                <AssetImage
                  id={props.image.id}
                  variant="original"
                  revision={props.image.revision}
                  class="compare-image"
                  alt="Original image preview"
                />
              </div>
              <span
                class="split-line"
                style={{ left: `${split()}%` }}
                aria-hidden="true"
                onPointerDown={(event) => {
                  if (!props.fullscreen || event.button !== 0) return;
                  event.preventDefault();
                  event.stopPropagation();
                  event.currentTarget.setPointerCapture(event.pointerId);
                  moveSplit(event);
                }}
                onPointerMove={moveSplit}
              >
                <span class="split-handle">
                  <Icon name="splitArrows" size={16} />
                </span>
              </span>
              <Show when={!props.fullscreen}>
                {splitInput('split-control')}
                <span class="preview-label before-label">Original</span>
                <span class="preview-label after-label">Optimized</span>
              </Show>
            </div>
          </div>
        </Show>
        <Show when={props.pending}>
          <div class="recompress-indicator" role="status">
            <span class="tiny-spinner" />
            Updating preview…
          </div>
        </Show>
      </div>
      <Show when={props.fullscreen}>
        <div class="fullscreen-split">
          <span>Original</span>
          {splitInput()}
          <span>Optimized</span>
        </div>
      </Show>
      <div class="preview-measurements">
        <span>
          {bytes(props.image.sourceBytes)}
          <small>Original</small>
        </span>
        <Icon name="arrow" size={16} />
        <span class="preview-result-size" data-testid="preview-bytes">
          {bytes(props.preview?.bytes ?? props.image.outputBytes)}
          <small>{formatName(props.preview?.format ?? props.image.outputFormat)}</small>
        </span>
      </div>
    </div>
  );
}
