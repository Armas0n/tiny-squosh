import { batch, createEffect, createMemo, createSignal, on, onCleanup, Show } from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import { api, errorMessage } from '../api';
import { bytes, formatName, qualityDefault, saving, settingsEqual } from '../format';
import { defaults, type EncodeSettings, type ImageResult, type PreviewResult } from '../types';
import { ComparePreview } from './ComparePreview';
import { FullscreenPreview } from './FullscreenPreview';
import { Icon } from './Icon';
import { SelectField } from './SelectField';

const metadataOptions = [
  { value: 'strip', label: 'Remove all metadata' },
  { value: 'colorProfile', label: 'Keep color profile only' },
  { value: 'preserve', label: 'Keep metadata', description: 'Includes GPS and camera details when present' },
] as const;

export function Inspector(props: {
  image: ImageResult | null;
  selectedCount: number;
  applying: boolean;
  onApply: (settings: EncodeSettings) => void;
  onDownload: (image: ImageResult) => void;
  onRetry: (id: string) => void;
}) {
  const [draft, setDraft] = createStore<EncodeSettings>({ ...defaults });
  const [preview, setPreview] = createSignal<PreviewResult | null>(null);
  const [pending, setPending] = createSignal(false);
  const [error, setError] = createSignal('');
  const [retry, setRetry] = createSignal(0);
  const [fullscreen, setFullscreen] = createSignal(false);
  const format = createMemo(() => draft.format ?? props.image?.sourceFormat ?? 'webp');
  const dirty = createMemo(() => (props.image ? !settingsEqual(draft, props.image.settings) : false));
  const enabled = createMemo(() => props.image?.status === 'ready');
  const validation = createMemo(() => {
    const image = props.image;
    if (!image) return '';
    if (draft.width !== null && (draft.width < 1 || draft.width > (image.sourceWidth ?? 16384)))
      return 'Width must be positive and no larger than the original.';
    if (draft.height !== null && (draft.height < 1 || draft.height > (image.sourceHeight ?? 16384)))
      return 'Height must be positive and no larger than the original.';
    return '';
  });
  let sequence = 0;
  createEffect(
    on(
      () => [props.image?.id, props.image?.revision],
      () => {
        batch(() => {
          setDraft(reconcile({ ...(props.image?.settings ?? defaults) }));
          setPreview(null);
          setError('');
          setPending(false);
          setFullscreen(false);
        });
      },
    ),
  );
  createEffect(() => {
    const image = props.image;
    const settings: EncodeSettings = { ...draft };
    const changed = dirty();
    const invalid = validation();
    retry();
    const request = ++sequence;
    if (!image || !enabled() || !changed || invalid) {
      setPending(false);
      if (!changed) setPreview(null);
      return;
    }
    setPending(true);
    setError('');
    const timer = window.setTimeout(() => {
      void api
        .preview(image.id, settings)
        .then((result) => {
          if (request === sequence) setPreview(result);
        })
        .catch((error) => {
          if (request === sequence) setError(errorMessage(error));
        })
        .finally(() => {
          if (request === sequence) setPending(false);
        });
    }, 300);
    onCleanup(() => window.clearTimeout(timer));
  });
  const dimensions = createMemo(() => {
    const image = props.image;
    const w = image?.sourceWidth ?? 0;
    const h = image?.sourceHeight ?? 0;
    if (!draft.lockAspect || !w || !h || validation()) return { width: draft.width, height: draft.height };
    if (draft.width === null && draft.height === null) return { width: null, height: null };
    const scale = Math.min((draft.width ?? w) / w, (draft.height ?? h) / h);
    return { width: Math.max(1, Math.round(w * scale)), height: Math.max(1, Math.round(h * scale)) };
  });
  function resizeInput(axis: 'width' | 'height') {
    const id = `resize-${axis}`;
    const label = axis === 'width' ? 'Width' : 'Height';
    const sourceSize = () => (axis === 'width' ? props.image?.sourceWidth : props.image?.sourceHeight);
    return (
      <label for={id}>
        <span>{label}</span>
        <div>
          <input
            id={id}
            aria-label={label}
            type="number"
            min="1"
            max={sourceSize() ?? 16384}
            placeholder={String(sourceSize() ?? '—')}
            value={dimensions()[axis] ?? ''}
            onInput={(event) => {
              const value = event.currentTarget.value;
              batch(() => {
                setDraft(axis, value === '' ? null : Number(value));
                if (draft.lockAspect) setDraft(axis === 'width' ? 'height' : 'width', null);
              });
            }}
          />
          <span>px</span>
        </div>
      </label>
    );
  }
  const saved = createMemo(() =>
    props.image
      ? saving(
          props.image.sourceBytes,
          preview()?.bytes ?? props.image.outputBytes ?? props.image.sourceBytes,
        )
      : 0,
  );

  return (
    <aside class="inspector" aria-label="Image inspector">
      <div class="inspector-heading">
        <h2 id="inspector-heading" tabIndex={-1}>
          Inspector
        </h2>
        <Show when={enabled()}>
          <div class="expand-preview-action">
            <button
              class="icon-button"
              aria-label="Full-screen preview"
              title="Full-screen preview"
              onClick={(event) => {
                event.currentTarget.focus({ preventScroll: true });
                setFullscreen(true);
              }}
            >
              <Icon name="expand" size={18} />
            </button>
          </div>
        </Show>
      </div>
      <Show
        when={props.image}
        fallback={
          <div class="inspector-empty">
            <div class="inspector-empty-art">
              <Icon name="shrink" size={28} />
            </div>
            <p>Select an image to inspect it.</p>
          </div>
        }
      >
        {(image) => (
          <>
            <div class="inspector-file">
              <span class="format-tag">{formatName(image().sourceFormat)}</span>
              <strong title={image().originalName}>{image().originalName}</strong>
              <span>
                {image().sourceWidth
                  ? `${image().sourceWidth} × ${image().sourceHeight} px`
                  : 'Waiting for validation'}
              </span>
            </div>
            <Show when={fullscreen()}>
              <FullscreenPreview
                image={image()}
                preview={preview()}
                pending={pending()}
                onClose={() => setFullscreen(false)}
              />
            </Show>
            <ComparePreview image={image()} preview={preview()} pending={pending()} />
            <Show when={image().error}>
              <div class="inspector-error">
                <Icon name="warning" size={17} />
                <p>{image().error}</p>
                <button class="text-button" onClick={() => props.onRetry(image().id)}>
                  Retry image
                </button>
              </div>
            </Show>
            <fieldset class="inspector-controls" disabled={!enabled()}>
              <legend class="sr-only">Compression settings</legend>
              <div class="control-group">
                <SelectField<NonNullable<EncodeSettings['format']> | 'auto'>
                  id="output-format"
                  label="Output format"
                  options={[
                    { value: 'auto', label: `Keep original (${formatName(image().sourceFormat)})` },
                    { value: 'webp', label: 'WebP', description: 'Smaller, modern files' },
                    { value: 'jpeg', label: 'JPEG', description: 'Widely compatible' },
                    { value: 'png', label: 'PNG', description: 'Lossless' },
                  ]}
                  value={draft.format ?? 'auto'}
                  disabled={!enabled()}
                  onChange={(value) =>
                    batch(() => {
                      setDraft('format', value === 'auto' ? null : value);
                      setDraft('quality', null);
                    })
                  }
                />
                <span class="control-note">
                  {format() === 'png'
                    ? 'OxiPNG · every pixel preserved'
                    : format() === 'jpeg'
                      ? 'MozJPEG · transparency becomes white'
                      : 'libwebp · transparency preserved'}
                </span>
              </div>
              <div class="control-group">
                <div class="label-row">
                  <label for="quality">Quality</label>
                  <output for="quality" class="quality-value">
                    {format() === 'png' ? 'Lossless' : (draft.quality ?? qualityDefault(format()))}
                  </output>
                </div>
                <input
                  id="quality"
                  type="range"
                  min="1"
                  max="100"
                  step="1"
                  disabled={format() === 'png'}
                  value={draft.quality ?? qualityDefault(format())}
                  onInput={(event) => setDraft('quality', Number(event.currentTarget.value))}
                />
              </div>
              <div class="control-group resize-group">
                <div class="label-row">
                  <span class="control-label">Resize</span>
                  <button
                    class="text-button small"
                    onClick={() =>
                      batch(() => {
                        setDraft('width', null);
                        setDraft('height', null);
                      })
                    }
                    disabled={draft.width === null && draft.height === null}
                  >
                    Reset
                  </button>
                </div>
                <div class="dimension-inputs">
                  {resizeInput('width')}
                  <span class="dimension-times">×</span>
                  {resizeInput('height')}
                </div>
                <label class="checkbox-label">
                  <input
                    type="checkbox"
                    checked={draft.lockAspect}
                    onChange={(event) => setDraft('lockAspect', event.currentTarget.checked)}
                  />
                  <span>Lock aspect ratio</span>
                </label>
                <Show when={validation()}>
                  <p class="field-error" role="alert">
                    {validation()}
                  </p>
                </Show>
              </div>
              <div class="control-group metadata-group">
                <SelectField
                  id="metadata"
                  label="Metadata"
                  options={metadataOptions}
                  value={draft.metadata}
                  disabled={!enabled()}
                  onChange={(value) => setDraft('metadata', value)}
                />
                <span class="control-note">
                  <Icon name="shield" size={12} />
                  {draft.metadata === 'preserve'
                    ? 'Keeps supported tags, including location when present.'
                    : 'Location and other EXIF tags are removed.'}
                </span>
              </div>
            </fieldset>
            <Show when={error()}>
              <div class="preview-error" role="alert">
                {error()}{' '}
                <button class="text-button" onClick={() => setRetry((value) => value + 1)}>
                  Retry preview
                </button>
              </div>
            </Show>
            <div class="inspector-apply">
              <div class="estimate-line">
                <span>{dirty() ? 'Preview estimate' : 'Optimized result'}</span>
                <strong classList={{ growth: saved() < 0 }}>
                  {Math.abs(saved())}% {saved() < 0 ? 'larger' : 'smaller'}
                </strong>
              </div>
              <button
                class="button primary full-width"
                disabled={
                  props.applying ||
                  !enabled() ||
                  !dirty() ||
                  Boolean(validation()) ||
                  pending() ||
                  Boolean(error())
                }
                onClick={() => props.onApply({ ...draft })}
              >
                <Icon name="check" />
                {props.applying
                  ? 'Applying…'
                  : `Apply to ${props.selectedCount > 1 ? `${props.selectedCount} selected images` : 'selected image'}`}
              </button>
              <Show when={dirty()}>
                <p class="apply-note">Apply changes to update the selected files.</p>
              </Show>
              <button
                class="button secondary full-width save-single"
                disabled={!enabled() || dirty()}
                onClick={() => props.onDownload(image())}
              >
                <Icon name="download" size={16} />
                Save optimized image <span>{bytes(image().outputBytes)}</span>
              </button>
            </div>
          </>
        )}
      </Show>
    </aside>
  );
}
