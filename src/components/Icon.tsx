import type { JSX } from 'solid-js';

const paths = {
  plus: 'M12 5v14M5 12h14',
  upload: 'M12 16V3m-5 5 5-5 5 5M4 16v4a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-4',
  download: 'M12 3v12m-5-5 5 5 5-5M4 16v4a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-4',
  check: 'm5 12 4 4L19 6',
  close: 'm6 6 12 12M6 18 18 6',
  arrow: 'M5 12h14m-5-5 5 5-5 5',
  chevron: 'm8 4 8 8-8 8',
  chevronDown: 'm6 9 6 6 6-6',
  splitArrows: 'm8 7-5 5 5 5m8-10 5 5-5 5',
  image:
    'M4 3h16a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1Zm-1 13 5-5 4 4 3-3 6 6M15.5 7.5h.01',
  shield: 'm12 3 8 3v6c0 5-8 9-8 9s-8-4-8-9V6l8-3Zm-4 9 3 3 5-6',
  lock: 'M7 11V7a5 5 0 0 1 10 0v4M5 11h14v10H5V11Zm7 4v2',
  settings: 'M9 3h6l1 3 3 1 2 5-2 5-3 1-1 3H9l-1-3-3-1-2-5 2-5 3-1 1-3Zm3 5a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z',
  archive: 'M3 4h18v4H3V4Zm2 4v13h14V8M9 12h6',
  retry: 'M3 10a9 9 0 1 1 2 8M3 4v6h6',
  trash: 'M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7',
  warning: 'm12 3 10 18H2L12 3Zm0 6v5m0 3h.01',
  copy: 'M8 8h13v13H8V8Zm-4 8H3V3h13v1',
  code: 'm8 6-6 6 6 6m8-12 6 6-6 6m-3-15-2 18',
  folder: 'M3 5h7l2 3h9v12H3V5Z',
  pause: 'M8 5v14m8-14v14',
  eye: 'M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12Zm10-3a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z',
  shrink: 'M3 3l6 6M3 9h6V3m12 18-6-6m0 6v-6h6',
  expand: 'M9 3H3v6m12-6h6v6M3 15v6h6m12-6v6h-6',
} satisfies Record<string, string>;

export type IconName = keyof typeof paths;
export function Icon(props: { name: IconName; class?: string; size?: number }): JSX.Element {
  return (
    <svg
      width={props.size ?? 18}
      height={props.size ?? 18}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.65"
      stroke-linecap="round"
      stroke-linejoin="round"
      class={props.class}
      aria-hidden="true"
    >
      <path d={paths[props.name]} />
    </svg>
  );
}
