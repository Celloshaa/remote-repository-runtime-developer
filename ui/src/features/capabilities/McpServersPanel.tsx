import { For, Show, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import { Dialog } from '../../design/composites/Dialog';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import { TextInput } from '../../design/primitives/TextInput';
import type { AppStore } from '../../app/store';
import type { McpCapabilityOperation } from '../../api/capabilities';

type McpServer = NonNullable<AppStore['state']['capabilities']>['mcp_servers'][number];
type McpAction = McpServer['allowed_actions'][number];
type Transport = 'stdio' | 'http';
type Binding = 'repository' | 'host' | 'remote';
type DialogMode = 'add' | 'install' | 'settings' | null;
type SettingsTab = 'form' | 'json';

function allowed(server: McpServer, action: McpAction): boolean {
  return server.allowed_actions.includes(action);
}

function blockedReason(server: McpServer, action: McpAction): string {
  return server.blocked_actions.find(blocked => blocked.action === action)?.reason ?? '';
}

function lifecycleLabel(server: McpServer): string {
  if (server.lifecycle_class === 'release') return 'Developer managed';
  if (server.lifecycle_class === 'owner') return 'Third-party';
  return 'Missing';
}

function lines(value: string): string[] {
  return value.split(/\r?\n/).map(item => item.trim()).filter(Boolean);
}

function pairLines(
  value: string,
  valueKey: 'value' | 'credential',
): Array<{ name: string; value?: string; credential?: string }> {
  return lines(value).map(entry => {
    const split = entry.indexOf('=');
    if (split <= 0) throw new Error('Expected NAME=' + (valueKey === 'credential' ? 'credential-reference' : 'value') + ' on each line.');
    const name = entry.slice(0, split).trim();
    const item = entry.slice(split + 1);
    if (!name || (valueKey === 'credential' && !item.trim())) {
      throw new Error('Entry names and credential references cannot be empty.');
    }
    return valueKey === 'credential' ? { name, credential: item.trim() } : { name, value: item };
  });
}

function entriesText(
  entries: Array<{ name: string; value?: string; credential?: string }>,
  valueKey: 'value' | 'credential',
): string {
  return entries.map(entry => entry.name + '=' + (valueKey === 'credential' ? entry.credential ?? '' : entry.value ?? '')).join('\n');
}

function protectedToolExposure(serverName: string): boolean {
  return serverName === 'octofs' || serverName === 'terminal';
}

export function McpServersPanel(props: {
  store: AppStore;
  targetProject: () => string;
}): JSX.Element {
  const state = props.store.state;
  const [dialogMode, setDialogMode] = createSignal<DialogMode>(null);
  const [tab, setTab] = createSignal<SettingsTab>('form');
  const [selected, setSelected] = createSignal<McpServer | null>(null);
  const [serverName, setServerName] = createSignal('');
  const [transport, setTransport] = createSignal<Transport>('stdio');
  const [binding, setBinding] = createSignal<Binding>('repository');
  const [endpoint, setEndpoint] = createSignal('');
  const [argsText, setArgsText] = createSignal('');
  const [allTools, setAllTools] = createSignal(true);
  const [toolsText, setToolsText] = createSignal('');
  const [envText, setEnvText] = createSignal('');
  const [envCredentialsText, setEnvCredentialsText] = createSignal('');
  const [headersText, setHeadersText] = createSignal('');
  const [headerCredentialsText, setHeaderCredentialsText] = createSignal('');
  const [jsonText, setJsonText] = createSignal('');
  const [formError, setFormError] = createSignal<string | null>(null);
  const [removeName, setRemoveName] = createSignal<string | null>(null);

  const [npmName, setNpmName] = createSignal('');
  const [npmPackage, setNpmPackage] = createSignal('');
  const [npmVersion, setNpmVersion] = createSignal('');
  const [npmEntry, setNpmEntry] = createSignal('');
  const [npmInstallScripts, setNpmInstallScripts] = createSignal(false);
  const [npmArgs, setNpmArgs] = createSignal('');
  const [npmTools, setNpmTools] = createSignal('');
  const [npmAllTools, setNpmAllTools] = createSignal(true);
  const [npmEnv, setNpmEnv] = createSignal('');
  const [npmEnvCredentials, setNpmEnvCredentials] = createSignal('');

  const busy = () =>
    state.capabilitiesConnection === 'loading' || state.capabilitiesConnection === 'mutating';

  function resetDialog(): void {
    setDialogMode(null);
    setSelected(null);
    setTab('form');
    setServerName('');
    setTransport('stdio');
    setBinding('repository');
    setEndpoint('');
    setArgsText('');
    setAllTools(true);
    setToolsText('');
    setEnvText('');
    setEnvCredentialsText('');
    setHeadersText('');
    setHeaderCredentialsText('');
    setJsonText('');
    setFormError(null);
    setNpmName('');
    setNpmPackage('');
    setNpmVersion('');
    setNpmEntry('');
    setNpmInstallScripts(false);
    setNpmArgs('');
    setNpmTools('');
    setNpmAllTools(true);
    setNpmEnv('');
    setNpmEnvCredentials('');
  }

  function canonicalConfig(): Record<string, unknown> {
    return {
      name: serverName().trim(),
      transport: transport(),
      binding: transport() === 'http' ? 'remote' : binding(),
      ...(transport() === 'stdio' ? { command: endpoint().trim() } : { url: endpoint().trim() }),
      args: lines(argsText()),
      env: pairLines(envText(), 'value'),
      env_credentials: pairLines(envCredentialsText(), 'credential'),
      http_headers: pairLines(headersText(), 'value'),
      http_header_credentials: pairLines(headerCredentialsText(), 'credential'),
      tools: allTools() ? null : lines(toolsText()),
    };
  }

  function populateFromServer(server: McpServer): void {
    setSelected(server);
    setServerName(server.name);
    const nextTransport: Transport = server.transport === 'http' ? 'http' : 'stdio';
    setTransport(nextTransport);
    setBinding(
      server.execution_binding === 'host'
        ? 'host'
        : server.execution_binding === 'remote'
          ? 'remote'
          : 'repository',
    );
    setEndpoint(server.configuration.command ?? server.configuration.url ?? '');
    setArgsText(server.configuration.args.join('\n'));
    setAllTools(server.configuration.tools === null);
    setToolsText(server.configuration.tools?.join('\n') ?? '');
    setEnvText(entriesText(server.configuration.env, 'value'));
    setEnvCredentialsText(entriesText(server.configuration.env_credentials, 'credential'));
    setHeadersText(entriesText(server.configuration.http_headers, 'value'));
    setHeaderCredentialsText(entriesText(server.configuration.http_header_credentials, 'credential'));
    setFormError(null);
  }

  function beginSettings(server: McpServer): void {
    resetDialog();
    populateFromServer(server);
    setDialogMode('settings');
  }

  function beginAdd(): void {
    resetDialog();
    setDialogMode('add');
  }

  function beginInstall(): void {
    resetDialog();
    setDialogMode('install');
  }

  function applyJsonToForm(): boolean {
    try {
      const parsed = JSON.parse(jsonText()) as Record<string, unknown>;
      const nextTransport = parsed.transport === 'http' ? 'http' : 'stdio';
      setServerName(String(parsed.name ?? serverName()));
      setTransport(nextTransport);
      setBinding(parsed.binding === 'host' ? 'host' : parsed.binding === 'remote' ? 'remote' : 'repository');
      setEndpoint(String(nextTransport === 'stdio' ? parsed.command ?? '' : parsed.url ?? ''));
      setArgsText(Array.isArray(parsed.args) ? parsed.args.map(String).join('\n') : '');
      if (parsed.tools === null || parsed.tools === undefined) {
        setAllTools(true);
        setToolsText('');
      } else if (Array.isArray(parsed.tools)) {
        setAllTools(false);
        setToolsText(parsed.tools.map(String).join('\n'));
      } else {
        throw new Error('tools must be null or an array.');
      }
      const toPairs = (value: unknown, key: 'value' | 'credential') =>
        Array.isArray(value)
          ? value.map(entry => {
              if (!entry || typeof entry !== 'object') throw new Error('Configuration pair entries must be objects.');
              const record = entry as Record<string, unknown>;
              return String(record.name ?? '') + '=' + String(record[key] ?? '');
            }).join('\n')
          : '';
      setEnvText(toPairs(parsed.env, 'value'));
      setEnvCredentialsText(toPairs(parsed.env_credentials, 'credential'));
      setHeadersText(toPairs(parsed.http_headers, 'value'));
      setHeaderCredentialsText(toPairs(parsed.http_header_credentials, 'credential'));
      setFormError(null);
      return true;
    } catch (cause) {
      setFormError(cause instanceof Error ? cause.message : 'Invalid MCP JSON configuration.');
      return false;
    }
  }

  function selectTab(next: SettingsTab): void {
    if (next === tab()) return;
    if (next === 'json') {
      try {
        setJsonText(JSON.stringify(canonicalConfig(), null, 2));
        setFormError(null);
      } catch (cause) {
        setFormError(cause instanceof Error ? cause.message : 'Invalid form values.');
        return;
      }
    } else if (!applyJsonToForm()) {
      return;
    }
    setTab(next);
  }

  function operationFromForm(action: 'add-mcp' | 'edit-mcp'): McpCapabilityOperation {
    const config = canonicalConfig();
    const selectedServer = selected();
    const releaseManaged = selectedServer?.lifecycle_class === 'release';
    const operation: Record<string, unknown> = {
      action,
      name: String(config.name),
      args: config.args,
      env: config.env,
      env_credentials: config.env_credentials,
      http_headers: config.http_headers,
      http_header_credentials: config.http_header_credentials,
    };
    if (!protectedToolExposure(String(config.name))) {
      if (config.tools === null) operation.clear_tools = true;
      else operation.tools = config.tools;
    }
    if (action === 'add-mcp' || !releaseManaged) {
      operation.transport = config.transport;
      operation.binding = config.binding;
      if (config.transport === 'stdio') operation.command = config.command;
      else operation.url = config.url;
    }
    return operation as unknown as McpCapabilityOperation;
  }

  async function saveDefinition(): Promise<void> {
    setFormError(null);
    if (tab() === 'json' && !applyJsonToForm()) return;
    if (!serverName().trim() || !endpoint().trim()) {
      setFormError('Name and endpoint are required.');
      return;
    }
    try {
      const action = dialogMode() === 'add' ? 'add-mcp' : 'edit-mcp';
      if (await props.store.changeCapability(operationFromForm(action), '')) resetDialog();
    } catch (cause) {
      setFormError(cause instanceof Error ? cause.message : 'Invalid MCP definition.');
    }
  }

  async function installNpm(): Promise<void> {
    setFormError(null);
    if (!npmName().trim() || !npmPackage().trim() || !npmVersion().trim() || !npmEntry().trim()) return;
    try {
      const operation: McpCapabilityOperation = {
        action: 'install-mcp',
        name: npmName().trim(),
        source: 'npm',
        package: npmPackage().trim(),
        version: npmVersion().trim(),
        entry: npmEntry().trim(),
        binding: 'host',
        install_scripts: npmInstallScripts(),
        args: lines(npmArgs()),
        env: pairLines(npmEnv(), 'value') as Array<{ name: string; value: string }>,
        env_credentials: pairLines(npmEnvCredentials(), 'credential') as Array<{ name: string; credential: string }>,
        ...(npmAllTools() ? {} : { tools: lines(npmTools()) }),
      };
      if (await props.store.changeCapability(operation, '')) resetDialog();
    } catch (cause) {
      setFormError(cause instanceof Error ? cause.message : 'Invalid npm MCP definition.');
    }
  }

  async function testServer(server: McpServer): Promise<void> {
    if (!props.targetProject()) {
      setFormError('Select a repository above to test this provider in its execution environment.');
      return;
    }
    await props.store.changeCapability({ action: 'test-mcp', name: server.name }, props.targetProject());
  }

  async function lifecycle(server: McpServer, action: 'enable-mcp' | 'disable-mcp' | 'repair-mcp' | 'reinstall-mcp'): Promise<void> {
    await props.store.changeCapability({ action, name: server.name }, '');
  }

  const settingsTitle = () => {
    if (dialogMode() === 'add') return 'Add MCP server';
    return `Settings · ${serverName()}`;
  };

  return (
    <Panel
      title="MCP servers"
      hint="MCP servers are Runner-global. Settings, lifecycle and tool exposure are managed here once for every repository."
      actions={
        <div class="rr-item__actions">
          <Button disabled={busy()} onClick={beginInstall}>Install npm MCP</Button>
          <Button disabled={busy()} onClick={beginAdd}>Add definition</Button>
        </div>
      }
    >
      <Show when={state.capabilitiesError}>
        {error => <p class="rr-empty" role="alert">{error()}</p>}
      </Show>
      <Show when={formError()}>
        {error => <p class="rr-empty" role="alert">{error()}</p>}
      </Show>
      <Show when={state.capabilitiesMutation?.test}>
        {result => (
          <div class="rr-banner rr-banner--notice" role="status">
            <p class="rr-banner__text">
              MCP test passed · {result().tool_count} tool(s) · {result().execution_binding} binding.
            </p>
          </div>
        )}
      </Show>

      <Show
        when={state.capabilities}
        fallback={<p class="rr-empty">{state.capabilitiesConnection === 'loading' ? 'Loading MCP state…' : 'MCP state is unavailable.'}</p>}
      >
        {snapshot => (
          <Show
            when={snapshot().mcp_servers.length > 0}
            fallback={<p class="rr-empty">No MCP server is configured on this Runner.</p>}
          >
            <ul class="rr-list" aria-label="Runner-global MCP servers">
              <For each={snapshot().mcp_servers}>
                {server => (
                  <li class="rr-item">
                    <div class="rr-item__main">
                      <span class="rr-item__name rr-machine">{server.name}</span>
                      <span class="rr-item__detail">
                        {lifecycleLabel(server)} · {server.transport === 'stdio' ? 'stdio' : server.transport === 'http' ? 'HTTP' : 'unknown'} · {server.execution_binding}
                      </span>
                      <Show when={server.configuration.command ?? server.configuration.url}>
                        {endpointValue => <span class="rr-item__detail rr-machine">{endpointValue()}</span>}
                      </Show>
                      <span class="rr-item__detail">
                        Tool exposure: {server.configuration.tools === null
                          ? 'all server tools'
                          : `${server.configuration.tools.length} allowed tool(s)`}
                      </span>
                      <Show when={protectedToolExposure(server.name)}>
                        <span class="rr-item__detail">
                          Tool exposure is release-owned for this authority-sensitive provider; Settings shows the exact list read-only.
                        </span>
                      </Show>
                      <Show when={server.provisioning}>
                        {receipt => (
                          <span class="rr-item__detail">
                            npm {receipt().package}@{receipt().version} · immutable receipt {receipt().lockfile_sha256.slice(0, 12)}…
                          </span>
                        )}
                      </Show>
                      <Show when={server.remediation}>
                        {message => <span class="rr-item__detail" role="alert">{message()}</span>}
                      </Show>
                    </div>
                    <div class="rr-item__actions">
                      <Badge>{server.lifecycle_class === 'release' ? 'Baseline / release' : 'Third-party'}</Badge>
                      <Badge tone={server.enabled ? 'ok' : 'neutral'}>{server.enabled ? 'Enabled' : 'Disabled'}</Badge>
                      <Badge tone={server.active_in_current_lease === true ? 'ok' : 'neutral'}>
                        {server.active_in_current_lease === true ? 'Captured by active work' : 'New work state'}
                      </Badge>
                      <Show when={allowed(server, 'test')}>
                        <Button disabled={busy()} onClick={() => void testServer(server)}>Test</Button>
                      </Show>
                      <Show when={allowed(server, 'edit')}>
                        <Button disabled={busy()} onClick={() => beginSettings(server)}>Settings…</Button>
                      </Show>
                      <Show when={server.enabled && allowed(server, 'disable')}>
                        <Button
                          disabled={busy()}
                          title={blockedReason(server, 'disable') || undefined}
                          onClick={() => void lifecycle(server, 'disable-mcp')}
                        >
                          Disable
                        </Button>
                      </Show>
                      <Show when={!server.enabled && allowed(server, 'enable')}>
                        <Button
                          disabled={busy()}
                          title={blockedReason(server, 'enable') || undefined}
                          onClick={() => void lifecycle(server, 'enable-mcp')}
                        >
                          Enable
                        </Button>
                      </Show>
                      <Show when={allowed(server, 'repair')}>
                        <Button
                          disabled={busy()}
                          title={blockedReason(server, 'repair') || undefined}
                          onClick={() => void lifecycle(server, 'repair-mcp')}
                        >
                          Repair
                        </Button>
                      </Show>
                      <Show when={allowed(server, 'reinstall')}>
                        <Button
                          disabled={busy()}
                          title={blockedReason(server, 'reinstall') || undefined}
                          onClick={() => void lifecycle(server, 'reinstall-mcp')}
                        >
                          Reinstall
                        </Button>
                      </Show>
                      <Show when={allowed(server, 'remove')}>
                        <Button variant="danger" disabled={busy()} onClick={() => setRemoveName(server.name)}>Remove</Button>
                      </Show>
                    </div>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        )}
      </Show>

      <Show when={dialogMode() === 'add' || dialogMode() === 'settings'}>
        <Dialog title={settingsTitle()} onClose={resetDialog}>
          <div class="rr-stack rr-mcp-settings-dialog">
            <div class="rr-tabs" role="tablist" aria-label="MCP settings representation">
              <Button disabled={busy()} variant={tab() === 'form' ? 'primary' : undefined} onClick={() => selectTab('form')}>Form</Button>
              <Button disabled={busy()} variant={tab() === 'json' ? 'primary' : undefined} onClick={() => selectTab('json')}>JSON</Button>
            </div>

            <Show when={tab() === 'form'} fallback={
              <label class="rr-field">
                <span class="rr-field__label">Canonical non-secret configuration</span>
                <textarea
                  class="rr-input rr-mcp-json"
                  dir="ltr"
                  spellcheck={false}
                  value={jsonText()}
                  disabled={busy()}
                  onInput={event => setJsonText(event.currentTarget.value)}
                />
                <span class="rr-field__hint">Secrets never appear here; credential fields contain Vault reference IDs only.</span>
              </label>
            }>
              <TextInput label="Server name" value={serverName()} onValue={setServerName} direction="ltr" disabled={busy() || dialogMode() === 'settings'} />
              <div class="rr-row">
                <label class="rr-field">
                  <span class="rr-field__label">Transport</span>
                  <select
                    class="rr-select"
                    value={transport()}
                    disabled={busy() || selected()?.lifecycle_class === 'release'}
                    onChange={event => {
                      const next = event.currentTarget.value as Transport;
                      setTransport(next);
                      setBinding(next === 'http' ? 'remote' : 'repository');
                      setEndpoint('');
                    }}
                  >
                    <option value="stdio">Local stdio</option>
                    <option value="http">Remote HTTP</option>
                  </select>
                </label>
                <label class="rr-field">
                  <span class="rr-field__label">Execution binding</span>
                  <select
                    class="rr-select"
                    value={transport() === 'http' ? 'remote' : binding()}
                    disabled={busy() || transport() === 'http' || selected()?.lifecycle_class === 'release'}
                    onChange={event => setBinding(event.currentTarget.value as Binding)}
                  >
                    <option value="repository">Repository target</option>
                    <option value="host">Native host</option>
                    <option value="remote">Remote</option>
                  </select>
                </label>
              </div>
              <TextInput
                label={transport() === 'stdio' ? 'Command' : 'MCP URL'}
                value={endpoint()}
                onValue={setEndpoint}
                direction="ltr"
                disabled={busy() || selected()?.lifecycle_class === 'release'}
              />
              <label class="rr-field">
                <span class="rr-field__label">Arguments · one per line</span>
                <textarea class="rr-input" dir="ltr" value={argsText()} disabled={busy()} onInput={event => setArgsText(event.currentTarget.value)} />
              </label>

              <div class="rr-settings-card">
                <div class="rr-settings-row">
                  <div>
                    <strong>Tool exposure</strong>
                    <span>{protectedToolExposure(serverName()) ? 'Protected authority boundary' : 'Expose all server tools or use an explicit allowlist.'}</span>
                  </div>
                  <label class="rr-component-select">
                    <input
                      type="checkbox"
                      checked={allTools()}
                      disabled={busy() || protectedToolExposure(serverName())}
                      onChange={event => setAllTools(event.currentTarget.checked)}
                    />
                    <span>All tools</span>
                  </label>
                </div>
                <Show when={!allTools()}>
                  <label class="rr-field">
                    <span class="rr-field__label">Allowed tool names · one per line</span>
                    <textarea
                      class="rr-input"
                      dir="ltr"
                      value={toolsText()}
                      disabled={busy() || protectedToolExposure(serverName())}
                      onInput={event => setToolsText(event.currentTarget.value)}
                    />
                  </label>
                </Show>
                <Show when={protectedToolExposure(serverName())}>
                  <p class="rr-item__detail">
                    OctoFS owns repository file operations and Terminal owns command execution. This separation prevents duplicate command/file authorities from conflicting.
                  </p>
                </Show>
              </div>

              <label class="rr-field">
                <span class="rr-field__label">Literal environment · NAME=value</span>
                <textarea class="rr-input" dir="ltr" value={envText()} disabled={busy()} onInput={event => setEnvText(event.currentTarget.value)} />
              </label>
              <label class="rr-field">
                <span class="rr-field__label">Environment credential references · NAME=vault-id</span>
                <textarea class="rr-input" dir="ltr" value={envCredentialsText()} disabled={busy()} onInput={event => setEnvCredentialsText(event.currentTarget.value)} />
              </label>
              <Show when={transport() === 'http'}>
                <label class="rr-field">
                  <span class="rr-field__label">Literal HTTP headers · NAME=value</span>
                  <textarea class="rr-input" dir="ltr" value={headersText()} disabled={busy()} onInput={event => setHeadersText(event.currentTarget.value)} />
                </label>
                <label class="rr-field">
                  <span class="rr-field__label">HTTP credential references · NAME=vault-id</span>
                  <textarea class="rr-input" dir="ltr" value={headerCredentialsText()} disabled={busy()} onInput={event => setHeaderCredentialsText(event.currentTarget.value)} />
                </label>
              </Show>
              <Show when={selected()?.provisioning}>
                {receipt => (
                  <div class="rr-settings-card">
                    <strong>Managed package</strong>
                    <span class="rr-item__detail">{receipt().package}@{receipt().version}</span>
                    <span class="rr-item__detail">Entry: <bdi dir="ltr">{receipt().entry}</bdi></span>
                    <span class="rr-item__detail">Lockfile SHA-256: <bdi dir="ltr">{receipt().lockfile_sha256}</bdi></span>
                  </div>
                )}
              </Show>
            </Show>

            <Show when={formError()}>
              {error => <p class="rr-empty" role="alert">{error()}</p>}
            </Show>
            <div class="rr-item__actions">
              <Button disabled={busy()} onClick={resetDialog}>Cancel</Button>
              <Button variant="primary" disabled={busy()} onClick={() => void saveDefinition()}>
                {dialogMode() === 'add' ? 'Add MCP' : 'Save settings'}
              </Button>
            </div>
          </div>
        </Dialog>
      </Show>

      <Show when={dialogMode() === 'install'}>
        <Dialog title="Install npm MCP" onClose={resetDialog}>
          <div class="rr-stack">
            <div class="rr-row">
              <TextInput label="Server name" value={npmName()} onValue={setNpmName} direction="ltr" disabled={busy()} />
              <TextInput label="npm package" value={npmPackage()} onValue={setNpmPackage} direction="ltr" placeholder="@scope/package" disabled={busy()} />
              <TextInput label="Exact version" value={npmVersion()} onValue={setNpmVersion} direction="ltr" placeholder="1.2.3" disabled={busy()} />
            </div>
            <TextInput label="MCP entry inside package" value={npmEntry()} onValue={setNpmEntry} direction="ltr" placeholder="dist/index.js" disabled={busy()} />
            <label class="rr-component-select">
              <input type="checkbox" checked={npmInstallScripts()} disabled={busy()} onChange={event => setNpmInstallScripts(event.currentTarget.checked)} />
              <span>Allow npm install scripts for this package</span>
            </label>
            <label class="rr-field">
              <span class="rr-field__label">Arguments · one per line</span>
              <textarea class="rr-input" dir="ltr" value={npmArgs()} disabled={busy()} onInput={event => setNpmArgs(event.currentTarget.value)} />
            </label>
            <label class="rr-component-select">
              <input type="checkbox" checked={npmAllTools()} disabled={busy()} onChange={event => setNpmAllTools(event.currentTarget.checked)} />
              <span>Expose all server tools</span>
            </label>
            <Show when={!npmAllTools()}>
              <label class="rr-field">
                <span class="rr-field__label">Allowed tool names · one per line</span>
                <textarea class="rr-input" dir="ltr" value={npmTools()} disabled={busy()} onInput={event => setNpmTools(event.currentTarget.value)} />
              </label>
            </Show>
            <label class="rr-field">
              <span class="rr-field__label">Literal environment · NAME=value</span>
              <textarea class="rr-input" dir="ltr" value={npmEnv()} disabled={busy()} onInput={event => setNpmEnv(event.currentTarget.value)} />
            </label>
            <label class="rr-field">
              <span class="rr-field__label">Credential references · NAME=vault-id</span>
              <textarea class="rr-input" dir="ltr" value={npmEnvCredentials()} disabled={busy()} onInput={event => setNpmEnvCredentials(event.currentTarget.value)} />
            </label>
            <Show when={formError()}>{error => <p class="rr-empty" role="alert">{error()}</p>}</Show>
            <div class="rr-item__actions">
              <Button disabled={busy()} onClick={resetDialog}>Cancel</Button>
              <Button
                variant="primary"
                disabled={busy() || !npmName().trim() || !npmPackage().trim() || !npmVersion().trim() || !npmEntry().trim()}
                onClick={() => void installNpm()}
              >
                Install MCP
              </Button>
            </div>
          </div>
        </Dialog>
      </Show>

      <Show when={removeName()}>
        {name => (
          <Dialog title={`Remove ${name()} from this Runner?`} onClose={() => setRemoveName(null)}>
            <div class="rr-stack">
              <p>Only owner-managed third-party MCPs can be removed. Existing work keeps its captured provider until it closes.</p>
              <div class="rr-item__actions">
                <Button disabled={busy()} onClick={() => setRemoveName(null)}>Cancel</Button>
                <Button
                  variant="danger"
                  disabled={busy()}
                  onClick={() => void props.store.changeCapability({ action: 'remove-mcp', name: name() }, '').then(ok => { if (ok) setRemoveName(null); })}
                >
                  Remove MCP
                </Button>
              </div>
            </div>
          </Dialog>
        )}
      </Show>
    </Panel>
  );
}
