import { createMemo, createSignal, onCleanup, onMount } from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import { api, call, errorMessage, importFiles, importPaths, native, pickImagePaths } from '../api';
import { active } from '../format';
import type { ProcessingJob, Workspace } from '../types';

interface WorkspaceError {
  message: string;
  retry?: () => Promise<void>;
}

export function useWorkspace() {
  const [state, setState] = createStore<Workspace>({
    jobs: [],
    mcp: { running: false, url: null, error: null },
  });
  const [loaded, setLoaded] = createSignal(false);
  const [refreshError, setRefreshError] = createSignal<WorkspaceError | null>(null);
  const [operationError, setOperationError] = createSignal<WorkspaceError | null>(null);
  const error = () => operationError() ?? refreshError();
  function dismissError() {
    if (operationError()) setOperationError(null);
    else setRefreshError(null);
  }
  function reportError(cause: unknown, retry?: () => Promise<void>) {
    setOperationError({ message: errorMessage(cause), retry });
  }
  const [notice, setNoticeText] = createSignal('');
  const [importing, setImporting] = createSignal(false);
  const [dragging, setDragging] = createSignal(false);
  const [archived, setArchived] = createSignal(false);
  const [focusedId, setFocusedId] = createSignal<string | null>(null);
  const [selection, setSelection] = createSignal(new Set<string>());
  const jobs = createMemo(() => state.jobs.filter((job) => Boolean(job.archivedAt) === archived()));
  const images = createMemo(() => jobs().flatMap((job) => job.images));
  const focused = createMemo(() => images().find((image) => image.id === focusedId()) ?? null);
  const running = createMemo(() => state.jobs.some((job) => job.images.some(active)));
  let fetching = false;
  let lastFetch = 0;
  let previousReady = 0;
  let noticeTimer: number | undefined;

  function setNotice(message: string) {
    window.clearTimeout(noticeTimer);
    setNoticeText(message);
    if (message) noticeTimer = window.setTimeout(() => setNoticeText(''), 3000);
  }

  onCleanup(() => window.clearTimeout(noticeTimer));

  async function refresh() {
    if (fetching) return;
    fetching = true;
    try {
      const workspace = await api.workspace();
      setState(reconcile(workspace));
      setLoaded(true);
      setRefreshError(null);
      lastFetch = Date.now();
      const ready = workspace.jobs
        .flatMap((job) => job.images)
        .filter((image) => image.status === 'ready').length;
      if (ready > previousReady)
        setNotice(`${ready} ${ready === 1 ? 'image is' : 'images are'} optimized and ready to save.`);
      previousReady = ready;
      const ids = new Set(workspace.jobs.flatMap((job) => job.images).map((image) => image.id));
      setSelection((current) => new Set([...current].filter((id) => ids.has(id))));
      if (!images().some((image) => image.id === focusedId()))
        setFocusedId(images().find((image) => image.status === 'ready')?.id ?? images()[0]?.id ?? null);
    } catch (error) {
      setRefreshError({ message: errorMessage(error), retry: refresh });
    } finally {
      fetching = false;
    }
  }

  async function accept(job: ProcessingJob | null) {
    if (!job) return;
    setArchived(false);
    setFocusedId(job.images[0]?.id ?? null);
    setSelection(new Set(job.images.map((image) => image.id)));
    await refresh();
    setNotice(
      `Added ${job.images.length} ${job.images.length === 1 ? 'image' : 'images'}. Processing locally.`,
    );
  }

  async function ingest(action: () => Promise<ProcessingJob | null>) {
    if (importing()) return;
    setImporting(true);
    setOperationError(null);
    try {
      await accept(await action());
    } catch (error) {
      reportError(error, () => ingest(action));
    } finally {
      setImporting(false);
    }
  }

  function importNativeImages(paths: string[] | null = null) {
    const key = crypto.randomUUID();
    // Keep the chosen paths and submission key when a failed import is retried.
    return ingest(async () => {
      paths ??= await pickImagePaths();
      return paths ? importPaths(paths, key) : null;
    });
  }

  function upload(files: File[]) {
    const key = crypto.randomUUID();
    return ingest(() => importFiles(files, key));
  }

  onMount(() => {
    void refresh();
    const timer = window.setInterval(() => {
      if (document.visibilityState === 'visible' && Date.now() - lastFetch > (running() ? 350 : 3000))
        void refresh();
    }, 500);
    const onFocus = () => void refresh();
    window.addEventListener('focus', onFocus);
    let unlisten: (() => void) | undefined;
    let disposed = false;
    if (native)
      void import('@tauri-apps/api/webview')
        .then(async ({ getCurrentWebview }) => {
          const listener = await getCurrentWebview().onDragDropEvent(({ payload }) => {
            setDragging(payload.type === 'enter' || payload.type === 'over');
            if (payload.type === 'drop') void importNativeImages(payload.paths);
          });
          if (disposed) listener();
          else unlisten = listener;
        })
        .catch((error) => reportError(error));
    onCleanup(() => {
      disposed = true;
      window.clearInterval(timer);
      window.removeEventListener('focus', onFocus);
      unlisten?.();
    });
  });

  return {
    state,
    loaded,
    error,
    dismissError,
    clearOperationError: () => setOperationError(null),
    reportError,
    notice,
    setNotice,
    importing,
    dragging,
    setDragging,
    archived,
    setArchived,
    jobs,
    images,
    focused,
    setFocusedId,
    selection,
    setSelection,
    running,
    refresh,
    chooseNative: () => importNativeImages(),
    upload,
    sample: () => ingest(async () => (await call<{ jobs: ProcessingJob[] }>('seed')).jobs[0] ?? null),
  };
}
