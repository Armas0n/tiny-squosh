export type OutputFormat = 'jpeg' | 'png' | 'webp';
export type ImageState = 'queued' | 'processing' | 'ready' | 'failed' | 'cancelled';
export interface EncodeSettings {
  format: OutputFormat | null;
  quality: number | null;
  width: number | null;
  height: number | null;
  lockAspect: boolean;
  metadata: 'strip' | 'colorProfile' | 'preserve';
}
export interface ImageResult {
  id: string;
  jobId: string;
  ordinal: number;
  originalName: string;
  sourceBytes: number;
  sourceFormat: OutputFormat | null;
  sourceWidth: number | null;
  sourceHeight: number | null;
  outputFormat: OutputFormat | null;
  outputWidth: number | null;
  outputHeight: number | null;
  outputBytes: number | null;
  status: ImageState;
  settings: EncodeSettings;
  revision: number;
  attempts: number;
  error: string | null;
  elapsedMs: number | null;
  createdAt: number;
  updatedAt: number;
}
export interface ProcessingJob {
  id: string;
  origin: string;
  status: string;
  createdAt: number;
  updatedAt: number;
  archivedAt: number | null;
  images: ImageResult[];
}
export interface McpStatus {
  running: boolean;
  url: string | null;
  error: string | null;
}
export interface Workspace {
  jobs: ProcessingJob[];
  mcp: McpStatus;
}
export interface AppSettings {
  mcpEnabled: boolean;
  mcpPort: number;
  mcpToken: string;
  allowedRoots: string[];
}
export interface SettingsResponse {
  settings: AppSettings;
  mcp: McpStatus;
  dataDir: string;
}
export interface PreviewResult {
  key: string;
  format: OutputFormat;
  bytes: number;
  width: number;
  height: number;
  elapsedMs: number;
}
export interface ExportResult {
  key: string;
  filename: string;
  bytes: number;
  filenames: string[];
  excluded: number;
}
export interface Confirmation {
  title: string;
  description: string;
  label: string;
  destructive?: boolean;
  action: () => Promise<void>;
}
export const defaults: EncodeSettings = {
  format: null,
  quality: null,
  width: null,
  height: null,
  lockAspect: true,
  metadata: 'strip',
};
