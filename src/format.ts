import type { EncodeSettings, ImageResult, OutputFormat } from './types';

export function settingsEqual(first: EncodeSettings, second: EncodeSettings): boolean {
  const keys = ['format', 'quality', 'width', 'height', 'lockAspect', 'metadata'] as const;
  return keys.every((key) => first[key] === second[key]);
}

export function bytes(value: number | null | undefined): string {
  if (value === null || value === undefined) return '—';
  if (value < 1024) return `${value} B`;
  const unit = value >= 1024 ** 3 ? 3 : value >= 1024 ** 2 ? 2 : 1;
  return `${new Intl.NumberFormat('en', { maximumFractionDigits: 1 }).format(value / 1024 ** unit)} ${['B', 'KiB', 'MiB', 'GiB'][unit]}`;
}
export const formatName = (value: OutputFormat | null) =>
  value === 'jpeg' ? 'JPEG' : (value?.toUpperCase() ?? 'Auto');
export const qualityDefault = (value: OutputFormat | null) =>
  value === 'jpeg' ? 80 : value === 'png' ? 100 : 78;
export const active = (image: ImageResult) => image.status === 'queued' || image.status === 'processing';
export const saving = (source: number, output: number) =>
  source ? Math.round(((source - output) / source) * 1000) / 10 : 0;
export const statusLabel = (image: ImageResult) =>
  ({ queued: 'Queued', processing: 'Compressing', ready: 'Ready', failed: 'Failed', cancelled: 'Cancelled' })[
    image.status
  ];
