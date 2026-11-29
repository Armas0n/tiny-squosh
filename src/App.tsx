import { createMemo, createRenderEffect, createSignal, onCleanup, onMount, Show } from 'solid-js';
import { api, native, saveExport } from './api';
import { appearanceKey, readAppearance, type Appearance } from './appearance';
import { active, bytes, saving } from './format';
import { useWorkspace } from './hooks/useWorkspace';
import type { Confirmation, EncodeSettings, ExportResult, ImageResult } from './types';
import { BatchList } from './components/BatchList';
import { CompletionDialog } from './components/CompletionDialog';
import { ConfirmDialog } from './components/ConfirmDialog';
import { DropZone } from './components/DropZone';
import { Icon } from './components/Icon';
import { Inspector } from './components/Inspector';
import { SettingsDialog } from './components/SettingsDialog';

export default function App() {
  const workspace = useWorkspace();
  let picker!: HTMLInputElement;
  const [settingsOpen, setSettingsOpen] = createSignal(false);
  const [appearance, setAppearance] = createSignal(readAppearance());
  const [applying, setApplying] = createSignal(false);
  const [confirmation, setConfirmation] = createSignal<Confirmation | null>(null);
  const [exporting, setExporting] = createSignal(false);
  const [completion, setCompletion] = createSignal<{ exported: ExportResult; saved: boolean } | null>(null);
  const ready = createMemo(() => workspace.images().filter((image) => image.status === 'ready'));
  const failures = createMemo(() =>
    workspace.images().filter((image) => image.status === 'failed' || image.status === 'cancelled'),
  );
  const pending = createMemo(() => workspace.images().filter(active));
  const original = createMemo(() => ready().reduce((total, image) => total + image.sourceBytes, 0));
  const optimized = createMemo(() => ready().reduce((total, image) => total + (image.outputBytes ?? 0), 0));
  const saved = createMemo(() => original() - optimized());
  const selectedIds = createMemo(() =>
    workspace
      .images()
      .filter((image) => workspace.selection().has(image.id))
      .map((image) => image.id),
  );
  createRenderEffect(() => {
    document.documentElement.dataset.theme = appearance().theme;
    document.documentElement.style.setProperty('--app-font-size', `${appearance().fontSize}px`);
  });
  function changeAppearance(value: Appearance) {
    setAppearance(value);
    try {
      localStorage.setItem(appearanceKey, JSON.stringify(value));
    } catch {
      workspace.setNotice('Appearance changed for this session.');
    }
  }
  function choose() {
    if (native) void workspace.chooseNative();
    else picker.click();
  }
  function inspect(id: string) {
    workspace.setFocusedId(id);
    if (window.matchMedia('(max-width: 1000px)').matches) {
      document.getElementById('inspector-heading')?.focus();
    }
  }
  function openSettings(event: MouseEvent & { currentTarget: HTMLButtonElement }) {
    event.currentTarget.focus({ preventScroll: true });
    setSettingsOpen(true);
  }
  async function run(action: () => Promise<unknown>, notice?: string) {
    workspace.clearOperationError();
    try {
      await action();
      await workspace.refresh();
      if (notice) workspace.setNotice(notice);
    } catch (error) {
      workspace.reportError(error, () => run(action, notice));
    }
  }
  function remove(images: ImageResult[]) {
    setConfirmation({
      title: `Remove ${images.length === 1 ? 'this image' : `${images.length} images`}?`,
      description:
        'This removes the selected local work and optimized copies from TinySquosh. Source files outside the app stay untouched.',
      label: 'Remove images',
      destructive: true,
      action: async () => {
        await api.remove(images.map((image) => image.id));
        await workspace.refresh();
        workspace.setNotice('Selected images removed from this workspace.');
      },
    });
  }
  async function apply(settings: EncodeSettings) {
    if (applying()) return;
    const ids = selectedIds().length ? selectedIds() : workspace.focused() ? [workspace.focused()!.id] : [];
    if (!ids.length) return;
    setApplying(true);
    try {
      await run(
        () => api.apply(ids, settings),
        `Recompressing ${ids.length} selected ${ids.length === 1 ? 'image' : 'images'}.`,
      );
    } finally {
      setApplying(false);
    }
  }
  async function download(images: ImageResult[], zip: boolean) {
    if (exporting()) return;
    setExporting(true);
    workspace.clearOperationError();
    try {
      const exported = await api.export(
        images.map((image) => image.id),
        zip,
      );
      const saved = await saveExport(exported);
      setCompletion({ exported, saved });
      workspace.setNotice(
        saved ? 'Optimized images exported.' : 'Export is ready. Choose Save again when you’re ready.',
      );
    } catch (error) {
      workspace.reportError(error, () => download(images, zip));
    } finally {
      setExporting(false);
    }
  }
  function changeView(archived: boolean) {
    workspace.setArchived(archived);
    workspace.setSelection(new Set<string>());
    workspace.setFocusedId(null);
    void workspace.refresh();
  }
  function toggleBatchArchive() {
    const archive = !workspace.archived();
    const jobIds = workspace.jobs().map((job) => job.id);
    const notice = archive ? 'Finished batches archived.' : 'Batches restored to your workspace.';
    void run(async () => {
      for (const id of jobIds) await api.archive(id, archive);
      workspace.setFocusedId(null);
    }, notice);
  }
  onMount(() => {
    const shortcut = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'o') {
        event.preventDefault();
        if (!document.querySelector('dialog[open]')) choose();
      }
    };
    window.addEventListener('keydown', shortcut);
    onCleanup(() => window.removeEventListener('keydown', shortcut));
  });

  return (
    <>
      <a class="skip-link" href="#workspace">
        Skip to workspace
      </a>
      <header class="app-header">
        <a
          class="brand"
          href="#workspace"
          aria-label="TinySquosh workspace"
          onClick={() => changeView(false)}
        >
          <img src="/favicon.svg" alt="" width="35" height="35" />
          <span>TinySquosh</span>
        </a>
        <nav aria-label="Main navigation">
          <button
            aria-current={!workspace.archived() ? 'page' : undefined}
            classList={{ current: !workspace.archived() }}
            onClick={() => changeView(false)}
          >
            <Icon name="image" size={17} /> Workspace
          </button>
          <button
            aria-current={workspace.archived() ? 'page' : undefined}
            classList={{ current: workspace.archived() }}
            onClick={() => changeView(true)}
          >
            <Icon name="archive" size={17} /> Archived{' '}
            <Show when={workspace.state.jobs.some((job) => job.archivedAt)}>
              <span>{workspace.state.jobs.filter((job) => job.archivedAt).length}</span>
            </Show>
          </button>
        </nav>
        <div class="header-actions">
          <button class="icon-button settings-button" aria-label="Open settings" onClick={openSettings}>
            <Icon name="settings" size={20} />
          </button>
        </div>
      </header>
      <main id="workspace" class="workspace-shell">
        <Show when={workspace.error()}>
          {(issue) => (
            <div class="error-banner" role="alert">
              <Icon name="warning" size={19} />
              <span>{issue().message}</span>
              <Show when={issue().retry}>
                <button class="text-button" onClick={() => void issue().retry?.()}>
                  Retry
                </button>
              </Show>
              <button class="icon-button" aria-label="Dismiss error" onClick={workspace.dismissError}>
                <Icon name="close" size={16} />
              </button>
            </div>
          )}
        </Show>
        <input
          ref={picker}
          type="file"
          hidden
          multiple
          accept=".jpg,.jpeg,.png,.webp"
          class="sr-only"
          tabIndex={-1}
          aria-label="Image files"
          onChange={(event) => {
            const files = Array.from(event.currentTarget.files ?? []);
            if (files.length) void workspace.upload(files);
            event.currentTarget.value = '';
          }}
        />

        <Show
          when={workspace.loaded() || workspace.error()}
          fallback={
            <div class="workspace-loading" role="status">
              Opening workspace…
            </div>
          }
        >
          <Show when={workspace.images().length || workspace.archived()}>
            <div class="workspace-title">
              <h1>{workspace.archived() ? 'Archive' : 'Workspace'}</h1>
              <div class="workspace-action-buttons">
                <Show when={workspace.images().length}>
                  <button class="text-button subdued" onClick={() => remove(workspace.images())}>
                    Clear {workspace.archived() ? 'archive' : 'all'}
                  </button>
                  <button
                    class="button primary"
                    disabled={!ready().length || exporting()}
                    onClick={() => void download(workspace.images(), true)}
                  >
                    <Icon name="download" /> {exporting() ? 'Preparing ZIP…' : 'Download all'}{' '}
                    <span class="button-count">{ready().length}</span>
                  </button>
                </Show>
              </div>
            </div>
          </Show>
          <Show when={!workspace.archived()}>
            <DropZone
              busy={workspace.importing()}
              dragging={workspace.dragging()}
              compact={workspace.images().length > 0}
              onChoose={choose}
              onSample={() => void workspace.sample()}
              onDrop={(files) => void workspace.upload(files)}
              onDrag={workspace.setDragging}
            />
          </Show>
          <Show when={workspace.images().length}>
            <div class="batch-overview">
              <div class="overview-label">
                <strong>{ready().length} ready</strong>
                <Show when={pending().length}>
                  <span>{pending().length} processing</span>
                </Show>
                <Show when={failures().length}>
                  <span>
                    {failures().length} {failures().length === 1 ? 'needs' : 'need'} attention
                  </span>
                </Show>
              </div>
              <div class="overview-numbers">
                <div>
                  <small>Original</small>
                  <span>{bytes(original())}</span>
                </div>
                <Icon name="arrow" size={17} />
                <div>
                  <small>Optimized</small>
                  <span>{bytes(optimized())}</span>
                </div>
                <div class="total-saved" classList={{ growth: saved() < 0 }}>
                  <small>{saved() < 0 ? 'Size increase' : 'Space saved'}</small>
                  <strong>
                    {bytes(Math.abs(saved()))}
                    <span>{Math.abs(saving(original(), optimized()))}%</span>
                  </strong>
                </div>
              </div>
            </div>
          </Show>
          <Show
            when={workspace.images().length}
            fallback={
              <Show when={workspace.archived()}>
                <section class="archive-empty">
                  <Icon name="archive" size={32} />
                  <h2>No archived batches</h2>
                  <p>Finished batches appear here when you archive them.</p>
                </section>
              </Show>
            }
          >
            <div class="workspace-grid">
              <div class="workspace-main">
                <BatchList
                  images={workspace.images()}
                  selected={workspace.selection()}
                  focusedId={workspace.focused()?.id ?? null}
                  onFocus={inspect}
                  onSelect={workspace.setSelection}
                  onRemove={remove}
                  onDownload={(images, zip) => void download(images, zip)}
                  onRetry={(ids) => void run(() => api.apply(ids, null), 'Retrying selected images.')}
                  onCancel={(ids) =>
                    void run(() => api.cancel(ids), 'Pending images cancelled. You can retry them anytime.')
                  }
                />

                <div class="queue-afterword">
                  <Show when={!pending().length}>
                    <button class="text-button" onClick={toggleBatchArchive}>
                      <Icon name={workspace.archived() ? 'retry' : 'archive'} size={14} />
                      {workspace.archived() ? 'Restore batches' : 'Archive finished'}
                    </button>
                  </Show>
                </div>
              </div>
              <Inspector
                image={workspace.focused()}
                selectedCount={selectedIds().length}
                applying={applying()}
                onApply={(settings) => void apply(settings)}
                onDownload={(image) => void download([image], false)}
                onRetry={(id) => void run(() => api.apply([id], null))}
              />
            </div>
          </Show>
        </Show>
      </main>
      <footer class="app-footer">
        <span>
          <Icon name="lock" size={15} /> Local processing
        </span>
        <button
          class="agent-status"
          classList={{ connected: workspace.state.mcp.running, failed: Boolean(workspace.state.mcp.error) }}
          onClick={openSettings}
        >
          <Icon name="code" size={16} />
          <span>
            {workspace.state.mcp.error
              ? 'Agent connection needs attention'
              : workspace.state.mcp.running
                ? 'Agent connection ready'
                : 'Agent connection off'}
          </span>
          <span class="status-dot" />
        </button>
      </footer>
      <Show when={workspace.notice()}>
        <div class="toast" role="status" aria-live="polite">
          <Icon name="check" size={16} />
          <span>{workspace.notice()}</span>
          <button
            class="icon-button"
            aria-label="Dismiss notification"
            onClick={() => workspace.setNotice('')}
          >
            <Icon name="close" size={14} />
          </button>
        </div>
      </Show>
      <Show when={confirmation()}>
        {(value) => <ConfirmDialog confirmation={value()} onClose={() => setConfirmation(null)} />}
      </Show>
      <Show when={settingsOpen()}>
        <SettingsDialog
          appearance={appearance()}
          onAppearance={changeAppearance}
          onClose={() => setSettingsOpen(false)}
          onSaved={() => {
            workspace.setNotice('Settings saved on this device.');
            void workspace.refresh();
          }}
        />
      </Show>
      <Show when={completion()}>
        {(value) => (
          <CompletionDialog
            exported={value().exported}
            saved={value().saved}
            onClose={() => setCompletion(null)}
            onSave={() => {
              const exported = value().exported;
              void run(async () => {
                if (await saveExport(exported)) setCompletion({ exported, saved: true });
              });
            }}
          />
        )}
      </Show>
    </>
  );
}
