import { convertFileSrc, invoke, isTauri } from '@tauri-apps/api/core';
import type {
  EncodeSettings,
  ExportResult,
  ProcessingJob,
  PreviewResult,
  SettingsResponse,
  Workspace,
} from './types';

export const native = isTauri();

export function errorMessage(error: unknown): string {
  if (typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string')
    return error.message;
  if (typeof error === 'string') return error;
  return 'Could not reach the local workspace. Retry or restart TinySquosh.';
}

async function response<T>(result: Response): Promise<T> {
  const body = await result.json();
  if (!result.ok)
    throw new Error(body.error?.message ?? 'The local request could not be completed. Please retry.');
  return body as T;
}

// Both transports delegate to the same Rust application runtime.
// https://v2.tauri.app/develop/calling-rust/
export async function call<T>(method: string, args: object = {}): Promise<T> {
  if (native) return invoke<T>('api', { method, args });
  return response<T>(
    await fetch('/api/rpc', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ method, args }),
    }),
  );
}

export const api = {
  workspace: () => call<Workspace>('workspace'),
  settings: () => call<SettingsResponse>('settings'),
  preview: (id: string, settings: EncodeSettings) => call<PreviewResult>('preview', { id, settings }),
  apply: (ids: string[], settings: EncodeSettings | null) => call('apply', { ids, settings }),
  cancel: (ids: string[]) => call('cancel', { ids }),
  remove: (ids: string[]) => call('remove', { ids }),
  archive: (jobId: string, archived: boolean) => call('archive', { jobId, archived }),
  export: (ids: string[], asZip = true) => call<ExportResult>('export', { ids, asZip }),
};

export async function importFiles(files: File[], key = crypto.randomUUID()): Promise<ProcessingJob> {
  const body = new FormData();
  for (const file of files) body.append('files', file);
  return (
    await response<{ job: ProcessingJob }>(
      await fetch(`/api/import?key=${encodeURIComponent(key)}`, { method: 'POST', body }),
    )
  ).job;
}

export async function importPaths(paths: string[], key = crypto.randomUUID()): Promise<ProcessingJob> {
  return (await invoke<{ job: ProcessingJob }>('import_paths', { key, paths })).job;
}

export async function pickImagePaths(): Promise<string[] | null> {
  const { open } = await import('@tauri-apps/plugin-dialog');
  const paths = await open({
    multiple: true,
    directory: false,
    title: 'Add images to TinySquosh',
    filters: [
      { name: 'Images', extensions: ['jpg', 'jpeg', 'png', 'webp'] },
      { name: 'All files', extensions: ['*'] },
    ],
  });
  if (!paths) return null;
  return Array.isArray(paths) ? paths : [paths];
}

export async function assetUrl(id: string, variant: string, revision = 0, key?: string): Promise<string> {
  if (native) return convertFileSrc(await invoke<string>('asset_path', { id, variant, key }));
  const query = new URLSearchParams({ revision: String(revision) });
  if (key) query.set('key', key);
  return `/api/assets/${encodeURIComponent(id)}/${variant}?${query}`;
}

export async function saveExport(exported: ExportResult): Promise<boolean> {
  if (native) {
    const { save } = await import('@tauri-apps/plugin-dialog');
    const extension = exported.filename.split('.').at(-1) ?? 'zip';
    const path = await save({
      title: 'Save optimized images',
      defaultPath: exported.filename,
      filters: [{ name: 'Optimized images', extensions: [extension] }],
    });
    if (!path) return false;
    await invoke('save_export', { key: exported.key, path });
  } else {
    const link = document.createElement('a');
    link.href = `/api/exports/${encodeURIComponent(exported.key)}`;
    link.download = exported.filename;
    document.body.append(link);
    link.click();
    link.remove();
  }
  return true;
}
