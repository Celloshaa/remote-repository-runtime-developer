import { For, Show, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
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

function readinessTone(kind: string, state: string): 'neutral' | 'ok' | 'warn' {
  if (kind !== 'verified') return state === 'missing-runner-config' ? 'warn' : 'neutral';
  return state === 'ready' ? 'ok' : 'warn';
}

function allowed(server: McpServer, action: McpAction): boolean {
  return server.allowed_actions.includes(action);
}

function blockedReason(server: McpServer, action: McpAction): string {
  return server.blocked_actions.find((blocked) => blocked.action === action)?.reason ?? '';
}

function lines(value: string): string[] | undefined {
  const trimmed = value.trim();
  if (!trimmed) return undefined;
  if (trimmed === '-') return [];
  return trimmed.split(/\r?\n/).map((item) => item.trim()).filter(Boolean);
}

function pairs(
  value: string,
  valueKey: 'value' | 'credential',
): Array<{ name: string; value?: string; credential?: string }> | undefined {
  const entries = lines(value);
  if (entries === undefined) return undefined;
  return entries.map((entry) => {
    const split = entry.indexOf('=');
    if (split <= 0 || split === entry.length - 1) {
      throw new Error('Expected NAME=' + (valueKey === 'credential' ? 'credential-reference' : 'value') + ' on each line.');
    }
    const name = entry.slice(0, split).trim();
    const item = entry.slice(split + 1).trim();
    if (!name || !item) throw new Error('Entry names and values cannot be empty.');
    return valueKey === 'credential'
      ? { name, credential: item }
      : { name, value: item };
  });
}

function lifecycleLabel(server: McpServer): string {
  switch (server.lifecycle_class) {
    case 'release': return 'Release managed';
    case 'owner': return 'Owner managed';
    case 'unmanaged': return 'Legacy unmanaged';
    default: return 'Missing definition';
  }
}

export function McpServersPanel(props: {
  store: AppStore;
  targetProject: () => string;
}): JSX.Element {
  const state = props.store.state;
  const busy = () =>
    state.capabilitiesConnection === 'loading' || state.capabilitiesConnection === 'mutating';

  const [mode, setMode] = createSignal<'add' | 'edit' | null>(null);
  const [releaseManaged, setReleaseManaged] = createSignal(false);
  const [serverName, setServerName] = createSignal('');
  const [transport, setTransport] = createSignal<Transport>('stdio');
  const [binding, setBinding] = createSignal<Binding>('repository');
  const [endpoint, setEndpoint] = createSignal('');
  const [argsText, setArgsText] = createSignal('');
  const [toolsText, setToolsText] = createSignal('');
  const [clearToolFilter, setClearToolFilter] = createSignal(false);
  const [envText, setEnvText] = createSignal('');
  const [envCredentialsText, setEnvCredentialsText] = createSignal('');
  const [headersText, setHeadersText] = createSignal('');
  const [headerCredentialsText, setHeaderCredentialsText] = createSignal('');
  const [formError, setFormError] = createSignal<string | null>(null);
  const [removeName, setRemoveName] = createSignal<string | null>(null);

  function resetForm(): void {
    setMode(null);
    setReleaseManaged(false);
    setServerName('');
    setTransport('stdio');
    setBinding('repository');
    setEndpoint('');
    setArgsText('');
    setToolsText('');
    setClearToolFilter(false);
    setEnvText('');
    setEnvCredentialsText('');
    setHeadersText('');
    setHeaderCredentialsText('');
    setFormError(null);
  }

  function beginAdd(): void {
    resetForm();
    setMode('add');
  }

  function beginEdit(server: McpServer): void {
    resetForm();
    setMode('edit');
    setReleaseManaged(server.lifecycle_class === 'release');
    setServerName(server.name);
    setTransport(server.transport === 'http' ? 'http' : 'stdio');
    setBinding(server.execution_binding === 'host'
      ? 'host'
      : server.execution_binding === 'remote'
        ? 'remote'
        : 'repository');
    setEndpoint(server.configuration.command ?? server.configuration.url ?? '');
    setToolsText(server.configuration.tool_filter.join('\n'));
    setClearToolFilter(false);
    setEnvCredentialsText(
      server.configuration.environment_credential_refs
        .map((item) => item.name + '=' + item.credential)
        .join('\n'),
    );
    setHeaderCredentialsText(
      server.configuration.http_header_credential_refs
        .map((item) => item.name + '=' + item.credential)
        .join('\n'),
    );
  }

  function changeTransport(next: Transport): void {
    setTransport(next);
    setBinding(next === 'http' ? 'remote' : 'repository');
    setEndpoint('');
    setEnvText('');
    setHeadersText('');
  }

  async function saveDefinition(): Promise<void> {
    const target = props.targetProject();
    if (!serverName().trim() || !endpoint().trim()) return;
    setFormError(null);
    try {
      const args = lines(argsText());
      const tools = lines(toolsText());
      const env = pairs(envText(), 'value');
      const envCredentials = pairs(envCredentialsText(), 'credential');
      const httpHeaders = pairs(headersText(), 'value');
      const httpHeaderCredentials = pairs(headerCredentialsText(), 'credential');
      let operation: McpCapabilityOperation;
      if (mode() === 'add') {
        operation = {
          action: 'add-mcp',
          name: serverName().trim(),
          transport: transport(),
          binding: transport() === 'http' ? 'remote' : binding(),
          ...(transport() === 'stdio'
            ? { command: endpoint().trim() }
            : { url: endpoint().trim() }),
          ...(args !== undefined ? { args } : {}),
          ...(tools !== undefined ? { tools } : {}),
          ...(env !== undefined ? { env: env as Array<{ name: string; value: string }> } : {}),
          ...(envCredentials !== undefined
            ? { env_credentials: envCredentials as Array<{ name: string; credential: string }> }
            : {}),
          ...(httpHeaders !== undefined
            ? { http_headers: httpHeaders as Array<{ name: string; value: string }> }
            : {}),
          ...(httpHeaderCredentials !== undefined
            ? { http_header_credentials: httpHeaderCredentials as Array<{ name: string; credential: string }> }
            : {}),
        };
      } else {
        operation = {
          action: 'edit-mcp',
          name: serverName(),
          ...(!releaseManaged()
            ? {
                transport: transport(),
                binding: transport() === 'http' ? 'remote' : binding(),
                ...(transport() === 'stdio'
                  ? { command: endpoint().trim() }
                  : { url: endpoint().trim() }),
              }
            : {}),
          ...(args !== undefined ? { args } : {}),
          ...(clearToolFilter() ? { clear_tools: true } : tools !== undefined ? { tools } : {}),
          ...(env !== undefined ? { env: env as Array<{ name: string; value: string }> } : {}),
          ...(envCredentials !== undefined
            ? { env_credentials: envCredentials as Array<{ name: string; credential: string }> }
            : {}),
          ...(httpHeaders !== undefined
            ? { http_headers: httpHeaders as Array<{ name: string; value: string }> }
            : {}),
          ...(httpHeaderCredentials !== undefined
            ? { http_header_credentials: httpHeaderCredentials as Array<{ name: string; credential: string }> }
            : {}),
        };
      }
      if (await props.store.changeCapability(operation, target)) resetForm();
    } catch (cause) {
      setFormError(cause instanceof Error ? cause.message : 'Invalid MCP definition.');
    }
  }

  async function testServer(server: McpServer): Promise<void> {
    if (!props.targetProject()) { setFormError("Select a repository to test this provider in its execution environment."); return; }
    await props.store.changeCapability(
      { action: 'test-mcp', name: server.name },
      props.targetProject(),
    );
  }

  return (
    <Panel
      title="MCP servers"
      hint="Configure providers once for every repository on this Runner. Providers start when needed. Secrets remain Vault references."
      actions={
        <>
          <Button disabled={busy()} onClick={beginAdd}>Add MCP server</Button>
          <Button disabled={busy()} onClick={() => void props.store.loadCapabilities()}>Refresh</Button>
        </>
      }
    >
      <Show when={state.capabilitiesError}>
        {(error) => <p class="rr-empty" role="alert">{error()}</p>}
      </Show>

      <Show when={formError()}>
        {(error) => <p role="alert" class="rr-empty">{error()}</p>}
      </Show>

      <Show when={state.capabilitiesMutation?.test}>
        {(result) => (
          <div class="rr-banner rr-banner--notice" role="status">
            <p class="rr-banner__text">
              MCP test passed · {result().tool_count} tool(s) · {result().execution_binding} binding{result().repository_execution_target ? ' · repository target ' + result().repository_execution_target : ' · repository target not applicable'}.
            </p>
          </div>
        )}
      </Show>

      <Show when={mode()}>
        <section class="rr-stack" aria-label={mode() === 'add' ? 'Add MCP server' : 'Edit MCP server'}>
          <h3>{mode() === 'add' ? 'Add MCP server' : (releaseManaged() ? 'Configure ' : 'Edit ') + serverName()}</h3>
          <TextInput
            label="Server name"
            value={serverName()}
            onValue={setServerName}
            disabled={mode() === 'edit' || busy()}
            direction="ltr"
            hint="Letters, numbers, dash, and underscore only."
          />
          <label class="rr-field">
            <span class="rr-field__label">Transport</span>
            <select
              class="rr-select"
              value={transport()}
              disabled={busy() || releaseManaged()}
              onChange={(event) => changeTransport(event.currentTarget.value as Transport)}
            >
              <option value="stdio">Local stdio</option>
              <option value="http">Remote HTTP</option>
            </select>
          </label>
          <Show when={transport() === 'stdio'}>
            <label class="rr-field">
              <span class="rr-field__label">Execution binding</span>
              <select
                class="rr-select"
                value={binding()}
                disabled={busy() || releaseManaged()}
                onChange={(event) => setBinding(event.currentTarget.value as Binding)}
              >
                <option value="repository">Repository target (native host / selected WSL)</option>
                <option value="host">Native host only</option>
              </select>
              <span class="rr-field__hint">Repository tools use the execution environment selected for that repository. Host tools run on this machine.</span>
            </label>
          </Show>
          <TextInput
            label={transport() === 'stdio' ? 'Command' : 'MCP URL'}
            value={endpoint()}
            onValue={setEndpoint}
            disabled={busy() || releaseManaged()}
            direction="ltr"
            hint={releaseManaged() ? 'Endpoint and execution binding are supplied by the signed marketplace component.' : undefined}
          />
          <details class="rr-owner-settings">
            <summary>Advanced definition fields</summary>
            <label class="rr-field">
              <span class="rr-field__label">Arguments · one per line</span>
              <textarea class="rr-input" dir="ltr" value={argsText()} disabled={busy()} onInput={(event) => setArgsText(event.currentTarget.value)} />
              <span class="rr-field__hint">During edit, blank preserves existing arguments; a single “-” clears them. Argument values are intentionally never returned by inventory.</span>
            </label>
            <label class="rr-field">
              <span class="rr-field__label">Tool filter · one tool per line</span>
              <textarea
                class="rr-input"
                dir="ltr"
                value={toolsText()}
                disabled={busy() || clearToolFilter()}
                onInput={(event) => setToolsText(event.currentTarget.value)}
              />
              <span class="rr-field__hint">Blank preserves on edit; “-” replaces the filter with an empty list.</span>
            </label>
            <Show when={mode() === 'edit'}>
              <label class="rr-field">
                <span>
                  <input
                    type="checkbox"
                    checked={clearToolFilter()}
                    disabled={busy()}
                    onChange={(event) => setClearToolFilter(event.currentTarget.checked)}
                  />
                  {' '}Use the server's full tool catalog
                </span>
                <span class="rr-field__hint">Removes the configured tool filter instead of editing runtime.json by hand.</span>
              </label>
            </Show>
            <Show when={transport() === 'stdio'}>
              <>
                <label class="rr-field">
                  <span class="rr-field__label">Literal environment · NAME=value</span>
                  <textarea class="rr-input" dir="ltr" value={envText()} disabled={busy()} onInput={(event) => setEnvText(event.currentTarget.value)} />
                  <span class="rr-field__hint">Literal values are accepted for non-secret configuration but never returned by inventory. Blank preserves on edit; “-” clears.</span>
                </label>
                <label class="rr-field">
                  <span class="rr-field__label">Environment credential references · NAME=vault-id</span>
                  <textarea class="rr-input" dir="ltr" value={envCredentialsText()} disabled={busy()} onInput={(event) => setEnvCredentialsText(event.currentTarget.value)} />
                  <span class="rr-field__hint">Only reference IDs are stored here. Secret values remain in Developer Vault.</span>
                </label>
              </>
            </Show>
            <Show when={transport() === 'http'}>
              <>
                <label class="rr-field">
                  <span class="rr-field__label">Literal HTTP headers · NAME=value</span>
                  <textarea class="rr-input" dir="ltr" value={headersText()} disabled={busy()} onInput={(event) => setHeadersText(event.currentTarget.value)} />
                  <span class="rr-field__hint">Credential-bearing headers must use Vault references. Literal values are not returned by inventory.</span>
                </label>
                <label class="rr-field">
                  <span class="rr-field__label">HTTP credential references · NAME=vault-id</span>
                  <textarea class="rr-input" dir="ltr" value={headerCredentialsText()} disabled={busy()} onInput={(event) => setHeaderCredentialsText(event.currentTarget.value)} />
                </label>
              </>
            </Show>
          </details>
          <div class="rr-item__actions">
            <Button disabled={busy()} onClick={resetForm}>Cancel</Button>
            <Button
              disabled={busy() || !serverName().trim() || !endpoint().trim()}
              onClick={() => void saveDefinition()}
            >
              {mode() === 'add' ? 'Add provider to Runner' : releaseManaged() ? 'Save configuration' : 'Save definition'}
            </Button>
          </div>
        </section>
      </Show>

      <Show
        when={state.capabilities}
        fallback={<p class="rr-empty">{state.capabilitiesConnection === 'loading' ? 'Loading MCP capability state…' : 'MCP capability state is not loaded.'}</p>}
      >
        {(snapshot) => (
          <Show when={snapshot().mcp_servers.length > 0} fallback={<p class="rr-empty">No provider is configured. Add a provider to make its tools available to work on this Runner.</p>}>
            <ul class="rr-list" aria-label="MCP servers configured on this Runner">
              <For each={snapshot().mcp_servers}>
                {(server) => (
                  <li class="rr-item">
                    <div class="rr-item__main">
                      <span class="rr-item__name rr-machine">{server.name}</span>
                      <span class="rr-item__detail">
                        {lifecycleLabel(server)} · {server.transport === 'stdio' ? 'Local stdio' : server.transport === 'http' ? 'Remote HTTP' : 'Unknown transport'} · {server.execution_binding} binding{server.binding_explicit ? '' : ' (legacy effective default)'}.
                      </span>
                      <Show when={server.configuration.command ?? server.configuration.url}>
                        {(endpointValue) => <span class="rr-item__detail rr-machine">{endpointValue()}</span>}
                      </Show>
                      <span class="rr-item__detail">
                        {server.readiness_kind === 'verified'
                          ? 'Provider-specific readiness: ' + server.readiness_state + '.'
                          : server.readiness_kind === 'not-probed'
                            ? 'Not live-probed; state: ' + server.readiness_state + '.'
                            : 'Readiness not applicable; state: ' + server.readiness_state + '.'}
                      </span>
                      <Show when={server.remediation}>
                        {(remediation) => <span class="rr-item__detail" dir="auto">{remediation()}</span>}
                      </Show>
                      <Show when={server.blocked_actions.length > 0}>
                        <span class="rr-item__detail">{blockedReason(server, 'edit')}</span>
                      </Show>
                    </div>
                    <div class="rr-item__actions">
                      <Badge tone={server.configured_on_runner ? 'ok' : 'warn'}>
                        {server.configured_on_runner ? 'Configured' : 'Missing config'}
                      </Badge>
                      <Badge tone={server.enabled ? 'ok' : 'neutral'}>
                        {server.enabled ? 'Enabled on this Runner' : 'Disabled on this Runner'}
                      </Badge>
                      <Badge tone={server.active_in_current_lease === true ? 'ok' : 'neutral'}>
                        {server.active_in_current_lease === null
                          ? 'No active work'
                          : server.active_in_current_lease
                            ? 'Available to active work'
                            : 'Available to new work'}
                      </Badge>
                      <Badge tone={readinessTone(server.readiness_kind, server.readiness_state)}>
                        {server.readiness_kind === 'verified' ? 'Probe: ' + server.readiness_state : 'Readiness: not probed'}
                      </Badge>
                      <Show when={allowed(server, 'test')}>
                        <Button disabled={busy()} onClick={() => void testServer(server)}>Test</Button>
                      </Show>
                      <Show when={allowed(server, 'edit')}>
                        <Button disabled={busy()} onClick={() => beginEdit(server)}>Edit</Button>
                      </Show>
                      <Show when={server.enabled && allowed(server, 'disable')}>
                        <Button disabled={busy()} onClick={() => void props.store.changeCapability({ action: 'disable-mcp', name: server.name }, props.targetProject())}>Disable on Runner</Button>
                      </Show>
                      <Show when={!server.enabled && allowed(server, 'enable')}>
                        <Button disabled={busy()} onClick={() => void props.store.changeCapability({ action: 'enable-mcp', name: server.name }, props.targetProject())}>Enable on Runner</Button>
                      </Show>
                      <Show when={allowed(server, 'remove')}>
                        <Button disabled={busy()} onClick={() => setRemoveName(server.name)}>Remove</Button>
                      </Show>
                    </div>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        )}
      </Show>

      <Show when={removeName()}>
        {(name) => (
          <div class="rr-banner rr-banner--warn" role="alert">
            <p class="rr-banner__text">
              Remove provider “{name()}” from this Runner? New work will no longer have access to it. Active work keeps its captured provider until it finishes.
            </p>
            <div class="rr-item__actions">
              <Button onClick={() => setRemoveName(null)}>Cancel</Button>
              <Button
                disabled={busy()}
                onClick={() => void props.store.changeCapability({ action: 'remove-mcp', name: name() }, props.targetProject()).then((ok) => { if (ok) setRemoveName(null); })}
              >
                Remove MCP
              </Button>
            </div>
          </div>
        )}
      </Show>
    </Panel>
  );
}
