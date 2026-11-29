import { createResource, Show } from 'solid-js';
import { assetUrl } from '../api';
import { Icon } from './Icon';

export function AssetImage(props: {
  id: string;
  variant: string;
  revision: number;
  previewKey?: string;
  alt?: string;
  class?: string;
}) {
  const [url] = createResource(
    () => ({ id: props.id, variant: props.variant, revision: props.revision, key: props.previewKey }),
    (value) => assetUrl(value.id, value.variant, value.revision, value.key),
  );
  return (
    <Show
      when={!url.error && url()}
      fallback={
        <span class="image-placeholder">
          <Icon name="image" size={22} />
        </span>
      }
    >
      <img
        src={url()}
        alt={props.alt ?? ''}
        class={props.class}
        loading={props.variant === 'thumbnail' ? 'lazy' : 'eager'}
        draggable={false}
      />
    </Show>
  );
}
