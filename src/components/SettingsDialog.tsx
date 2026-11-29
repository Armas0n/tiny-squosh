import { createEffect, createResource, createSignal, For, onCleanup, onMount, Show } from 'solid-js';
import { api, call, errorMessage, native } from '../api';
import { maxFontSize, minFontSize, themes, type Appearance } from '../appearance';
import { Icon } from './Icon';
import { SelectField } from './SelectField';

const agentTools = [
  ['compress_images', 'start a local batch'],
  ['list_jobs', 'find batches'],
  ['get_job', 'check results'],
  ['cancel_job', 'stop pending work'],
  ['recompress_images', 'change settings for selected images'],
  ['export_job', 'prepare one file or a batch ZIP'],
  ['read_export', 'download a prepared export in chunks'],
  ['delete_job', 'permanently remove a finished batch'],
] as const;

export function SettingsDialog(props: {
  appearance: Appearance;
  onAppearance: (appearance: Appearance) => void;
  onClose: () => void;
  onSaved: () => void;
}) {
  let dialog!: HTMLDialogElement;
  const previous = document.activeElement;
  const [data, { refetch }] = createResource(api.settings);
  const [enabled, setEnabled] = createSignal(true);
  const [port, setPort] = createSignal(47832);
  const [roots, setRoots] = createSignal<string[]>([]);
  const [folder, setFolder] = createSignal('');
  const [revealed, setRevealed] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal('');
  const [feedback, setFeedback] = createSignal('');
  onMount(() => dialog.showModal());
  onCleanup(() => {
    dialog.close();
    if (previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true });
  });
  const settingsData = () => (data.error ? undefined : data());
  createEffect(() => {
    const value = settingsData();
    if (value) {
      setEnabled(value.settings.mcpEnabled);
      setPort(value.settings.mcpPort || Number(new URL(value.mcp.url ?? 'http://127.0.0.1:47832').port));
      setRoots([...value.settings.allowedRoots]);
    }
  });

  async function addFolder() {
    try {
      let path = folder().trim();
      if (native) {
        const { open } = await import('@tauri-apps/plugin-dialog');
        const selected = await open({
          directory: true,
          multiple: false,
          title: 'Allow agent access to a folder',
        });
        if (!selected || Array.isArray(selected)) return;
        path = selected;
      }
      if (path && !roots().includes(path)) setRoots((current) => [...current, path]);
      setFolder('');
    } catch (error) {
      setError(errorMessage(error));
    }
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (busy()) return;
    setBusy(true);
    setError('');
    setFeedback('');
    try {
      await call('saveSettings', {
        mcpEnabled: enabled(),
        mcpPort: port(),
        allowedRoots: roots(),
      });
      props.onSaved();
      props.onClose();
    } catch (error) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  async function copy(value: string) {
    try {
      await navigator.clipboard.writeText(value);
      setFeedback('Copied to clipboard.');
    } catch {
      setError('Clipboard is unavailable. Select and copy the field manually.');
    }
  }

  return (
    <dialog
      ref={dialog}
      class="settings-dialog"
      aria-labelledby="settings-title"
      onCancel={(event) => {
        if (busy()) event.preventDefault();
        else props.onClose();
      }}
    >
      <div class="dialog-heading">
        <div>
          <h2 id="settings-title">Settings</h2>
        </div>
        <button class="icon-button" aria-label="Close settings" onClick={props.onClose} disabled={busy()}>
          <Icon name="close" size={21} />
        </button>
      </div>
      <div class="settings-body">
        <section class="settings-section" aria-labelledby="appearance-title">
          <div class="settings-section-heading">
            <div>
              <h3 id="appearance-title">Appearance</h3>
              <p>Changes apply immediately on this device.</p>
            </div>
          </div>
          <div class="appearance-fields">
            <div class="control-group">
              <SelectField
                id="color-theme"
                label="Color theme"
                options={themes}
                value={props.appearance.theme}
                onChange={(theme) => props.onAppearance({ ...props.appearance, theme })}
                portalMount={() => dialog}
              />
            </div>
            <div class="control-group">
              <div class="label-row">
                <label for="app-font-size">App font size</label>
                <span class="quality-value">{props.appearance.fontSize} px</span>
              </div>
              <input
                id="app-font-size"
                type="range"
                min={minFontSize}
                max={maxFontSize}
                step="1"
                value={props.appearance.fontSize}
                aria-valuetext={`${props.appearance.fontSize} pixels`}
                onInput={(event) =>
                  props.onAppearance({ ...props.appearance, fontSize: event.currentTarget.valueAsNumber })
                }
              />
              <div class="range-labels">
                <span>{minFontSize} px</span>
                <span>{maxFontSize} px</span>
              </div>
            </div>
          </div>
        </section>
      </div>
      <Show
        when={!data.loading}
        fallback={
          <div class="settings-loading" role="status">
            <span class="tiny-spinner" />
            Loading local settings…
          </div>
        }
      >
        <Show
          when={settingsData()}
          fallback={
            <div role="alert" class="settings-loading">
              Could not load settings.
              <button class="button secondary" onClick={() => void refetch()}>
                Retry
              </button>
            </div>
          }
        >
          {(value) => (
            <form onSubmit={(event) => void save(event)}>
              <div class="settings-body">
                <section class="settings-section">
                  <div class="settings-section-heading">
                    <div class="settings-symbol">
                      <Icon name="code" size={21} />
                    </div>
                    <div>
                      <h3>Agent connection</h3>
                      <p>Connect an MCP client to this workspace.</p>
                    </div>
                  </div>
                  <label class="mcp-switch">
                    <span>
                      <strong>Local MCP server</strong>
                      <small>Starts with TinySquosh. Runs only while the app is open.</small>
                    </span>
                    <input
                      type="checkbox"
                      role="switch"
                      aria-label="Enable local MCP server"
                      checked={enabled()}
                      onChange={(event) => setEnabled(event.currentTarget.checked)}
                    />
                    <span class="switch-track" aria-hidden="true" />
                  </label>
                  <div
                    class="connection-status"
                    classList={{ online: value().mcp.running, failed: Boolean(value().mcp.error) }}
                  >
                    <Icon
                      name={value().mcp.error ? 'warning' : value().mcp.running ? 'check' : 'pause'}
                      size={15}
                    />
                    <span>
                      {value().mcp.error ??
                        (value().mcp.running ? 'Listening on your device' : 'Server is off')}
                    </span>
                  </div>
                  <div class="connection-fields">
                    <label for="mcp-port">
                      Local port
                      <input
                        id="mcp-port"
                        type="number"
                        min="1024"
                        max="65535"
                        required
                        value={port()}
                        onInput={(event) => setPort(Number(event.currentTarget.value))}
                      />
                    </label>
                    <div>
                      <span class="control-label">Transport</span>
                      <span class="transport-value">
                        Streamable HTTP <span class="format-tag">MCP</span>
                      </span>
                    </div>
                  </div>
                  <label class="connection-field" for="mcp-endpoint">
                    Endpoint
                    <div class="copy-field">
                      <input
                        id="mcp-endpoint"
                        readonly
                        value={value().mcp.url ?? `http://127.0.0.1:${port()}/mcp`}
                      />
                      <button
                        type="button"
                        class="icon-button"
                        aria-label="Copy MCP endpoint"
                        onClick={() => void copy(value().mcp.url ?? `http://127.0.0.1:${port()}/mcp`)}
                      >
                        <Icon name="copy" size={15} />
                      </button>
                    </div>
                  </label>
                  <label class="connection-field" for="mcp-token">
                    Private connection token
                    <div class="copy-field">
                      <input
                        id="mcp-token"
                        type={revealed() ? 'text' : 'password'}
                        readonly
                        value={value().settings.mcpToken}
                        autocomplete="off"
                      />
                      <button
                        type="button"
                        class="icon-button"
                        aria-label={revealed() ? 'Hide connection token' : 'Show connection token'}
                        onClick={() => setRevealed(!revealed())}
                      >
                        <Icon name="eye" size={15} />
                      </button>
                      <button
                        type="button"
                        class="icon-button"
                        aria-label="Copy connection token"
                        onClick={() => void copy(value().settings.mcpToken)}
                      >
                        <Icon name="copy" size={15} />
                      </button>
                    </div>
                  </label>
                  <p class="control-note">
                    Connect with an <code>Authorization: Bearer</code> header. Keep this token private.
                  </p>
                  <details class="tool-details">
                    <summary>
                      Available agent tools <span>{agentTools.length} tools</span>
                    </summary>
                    <ul>
                      <For each={agentTools}>
                        {([name, description]) => (
                          <li>
                            <code>{name}</code> — {description}
                          </li>
                        )}
                      </For>
                    </ul>
                  </details>
                </section>
                <section class="settings-section folder-section">
                  <div class="label-row">
                    <h3>Folders your agent can read</h3>
                    <span class="count-badge">{roots().length}</span>
                  </div>
                  <p>Folder access is opt-in. Agents can also send image bytes directly.</p>
                  <Show
                    when={roots().length}
                    fallback={
                      <div class="no-folders">
                        <Icon name="lock" size={15} />
                        No folders shared.
                      </div>
                    }
                  >
                    <ul class="folder-list">
                      <For each={roots()}>
                        {(path) => (
                          <li>
                            <Icon name="folder" size={16} />
                            <span title={path}>{path}</span>
                            <button
                              class="icon-button"
                              type="button"
                              aria-label={`Revoke access to ${path}`}
                              onClick={() => setRoots((current) => current.filter((root) => root !== path))}
                            >
                              <Icon name="close" size={14} />
                            </button>
                          </li>
                        )}
                      </For>
                    </ul>
                  </Show>
                  <div class="add-folder">
                    <Show when={!native}>
                      <input
                        aria-label="Folder path for agent access"
                        placeholder="/path/to/your/images"
                        value={folder()}
                        onInput={(event) => setFolder(event.currentTarget.value)}
                      />
                    </Show>
                    <button type="button" class="button secondary small" onClick={() => void addFolder()}>
                      <Icon name="plus" size={15} />
                      Allow folder
                    </button>
                  </div>
                </section>
                <div class="storage-note">
                  <Icon name="shield" size={18} />
                  <div>
                    <strong>Workspace folder</strong>
                    <p>Workspace, originals, and settings are stored on this device.</p>
                    <code>{value().dataDir}</code>
                  </div>
                </div>
              </div>
              <div class="settings-error" role="alert">
                {error()}
              </div>
              <div class="settings-feedback" role="status">
                {feedback()}
              </div>
              <div class="dialog-actions settings-actions">
                <span>Agent settings apply when saved.</span>
                <button type="button" class="button secondary" onClick={props.onClose} disabled={busy()}>
                  Done
                </button>
                <button class="button primary" type="submit" disabled={busy()}>
                  {busy() ? 'Saving…' : 'Save settings'}
                </button>
              </div>
            </form>
          )}
        </Show>
      </Show>
    </dialog>
  );
}
