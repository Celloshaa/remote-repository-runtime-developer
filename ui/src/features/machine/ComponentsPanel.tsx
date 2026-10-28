import { For, Show, createMemo, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import { TextInput } from '../../design/primitives/TextInput';
import { requiredComponentsReady, type DeveloperComponent } from '../../api/components';
import type { AppStore } from '../../app/store';

function statusLabel(component: DeveloperComponent): string {
  switch (component.status) {
    case 'provided_by_system': return 'System managed';
    case 'update_available': return 'Packaged version available';
    case 'not_installed': return 'Not installed';
    case 'in_use': return 'In use';
    case 'incompatible': return 'Incompatible';
    default: return 'Installed';
  }
}

function statusTone(component: DeveloperComponent): 'neutral' | 'ok' | 'warn' {
  if (component.status === 'incompatible' || component.status === 'update_available') return 'warn';
  if (component.status === 'installed' || component.status === 'provided_by_system' || component.status === 'in_use') return 'ok';
  return 'neutral';
}

function classLabel(component: DeveloperComponent): string {
  if (component.class === 'core') return 'Core';
  if (component.class === 'recommended') return 'Recommended';
  return 'Optional';
}

function versionLabel(component: DeveloperComponent): string {
  if (!component.installed_version) return `Available ${component.available_version}`;
  if (component.update_available) {
    return `Installed ${component.installed_version} · available ${component.available_version}`;
  }
  return `Version ${component.installed_version}`;
}

export function ComponentsPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const busy = () => state.componentsConnection === 'mutating' || state.componentsConnection === 'loading';
  const supported = () => state.components?.supported ?? false;
  const [view, setView] = createSignal<'browse' | 'installed' | 'updates'>('browse');
  const [query, setQuery] = createSignal('');
  const visibleComponents = createMemo(() => {
    const needle = query().trim().toLowerCase();
    return (state.components?.components ?? []).filter((component) => {
      const matchesView = view() === 'browse'
        || (view() === 'installed' && component.installed_version !== null)
        || (view() === 'updates' && component.update_available);
      const haystack = [
        component.name,
        component.id,
        component.description,
        component.publisher,
        component.providers.join(' '),
        component.upstream.join(' '),
      ].join(' ').toLowerCase();
      return matchesView && (!needle || haystack.includes(needle));
    });
  });

  return (
    <div class="rr-stack" aria-label="Developer components">
      <div class="rr-item__actions">
        <Button disabled={busy()} onClick={() => void props.store.changeComponent('refresh')}>
          Refresh marketplace
        </Button>
        <Button
          disabled={busy() || !state.components}
          onClick={() => void props.store.changeComponent('install-selected')}
        >
          Install selected
        </Button>
        <Button
          disabled={busy() || !state.components?.update_count}
          onClick={() => void props.store.changeComponent('update-all')}
        >
          Update all
        </Button>
      </div>

      <p class="rr-item__detail">
        Marketplace entries are signed by Developer, downloaded over HTTPS from the catalog-declared release source, integrity-checked before activation, and may fall back to an exact offline bundle. Provider configuration and enablement stay under the existing MCP server lifecycle.
      </p>

      <div class="rr-item__actions" role="group" aria-label="Marketplace view">
        <Button disabled={busy()} onClick={() => setView('browse')}>Browse</Button>
        <Button disabled={busy()} onClick={() => setView('installed')}>Installed</Button>
        <Button disabled={busy()} onClick={() => setView('updates')}>Updates</Button>
      </div>
      <TextInput
        label="Search marketplace"
        value={query()}
        onValue={setQuery}
        disabled={busy()}
        direction="ltr"
        hint="Search by component, provider, publisher, or upstream source."
      />

      <Show when={state.componentsError}>
        {(message) => <p class="rr-empty" role="alert">{message()}</p>}
      </Show>

      <Show when={state.componentsConnection === 'loading'}>
        <p class="rr-item__detail" role="status">Loading component catalog…</p>
      </Show>

      <Show when={state.components && !supported()}>
        <div class="rr-settings-card">
          <strong>Component management is available on packaged Windows Developer installations.</strong>
          <p class="rr-item__detail">
            This machine keeps its existing platform-managed tooling; no component install action is available here.
          </p>
        </div>
      </Show>

      <Show when={state.components && supported()}>
        <div class="rr-item__actions">
          <Badge tone={!requiredComponentsReady(state.components) || state.components!.update_count > 0 ? 'warn' : 'ok'}>
            {!requiredComponentsReady(state.components) ? 'Required setup incomplete' : state.components!.update_count > 0
              ? `${state.components!.update_count} update(s) available`
              : 'Required components installed'}
          </Badge>
          <Badge>Catalog {state.components!.catalog_version ?? 'baseline'}</Badge>
          <Badge>Core {state.components!.core_version}</Badge>
        </div>

        <div class="rr-stack">
          <For each={visibleComponents()}>
            {(component) => (
              <article class="rr-settings-card rr-stack" aria-label={component.name}>
                <div class="rr-component-head">
                  <div>
                    <div class="rr-item__actions">
                      <strong>{component.name}</strong>
                      <Badge>{classLabel(component)}</Badge>
                      <Badge tone={statusTone(component)}>{statusLabel(component)}</Badge>
                    </div>
                    <p class="rr-item__detail">{component.description}</p>
                  </div>
                  <Show when={component.class !== 'core'}>
                    <label class="rr-component-select">
                      <input
                        type="checkbox"
                        checked={component.selected}
                        disabled={busy()}
                        onChange={(event) =>
                          void props.store.changeComponent(
                            event.currentTarget.checked ? 'select' : 'deselect',
                            component.id,
                          )
                        }
                      />
                      <span>Selected</span>
                    </label>
                  </Show>
                </div>

                <div class="rr-component-meta">
                  <span>{versionLabel(component)}</span>
                  <span>Publisher: {component.publisher}</span>
                  <span>
                    {component.management === 'system'
                      ? 'Compatible system installation'
                      : component.management === 'developer'
                        ? 'Developer-managed activation'
                        : 'Available from marketplace'}
                  </span>
                  <span class="rr-machine">Distribution: {component.source}</span>
                  <Show when={component.upstream.length > 0}>
                    <span class="rr-machine">Upstream: {component.upstream.join(' · ')}</span>
                  </Show>
                  <Show when={component.providers.length > 0}>
                    <span>Providers: {component.providers.join(', ')} · configure/test/enable/disable under MCP servers.</span>
                  </Show>
                  <Show when={component.dependencies.length > 0}>
                    <span>Requires {component.dependencies.join(', ')}</span>
                  </Show>
                </div>

                <div class="rr-item__actions">
                  <Show when={!component.installed_version && component.compatible}>
                    <Button
                      variant="primary"
                      disabled={busy()}
                      onClick={() => void props.store.changeComponent('install', component.id)}
                    >
                      Install
                    </Button>
                  </Show>
                  <Show when={component.update_available && component.compatible}>
                    <Button
                      variant="primary"
                      disabled={busy()}
                      onClick={() => void props.store.changeComponent('install', component.id)}
                    >
                      Update
                    </Button>
                  </Show>
                  <Show when={component.installed_version && component.management === 'developer'}>
                    <Button
                      disabled={busy() || component.in_use}
                      title={component.in_use ? 'Close active work using this component before repair.' : undefined}
                      onClick={() => void props.store.changeComponent('repair', component.id)}
                    >
                      Repair
                    </Button>
                  </Show>
                  <Show when={component.installed_version && component.class !== 'core'}>
                    <Button
                      variant="danger"
                      disabled={busy() || component.in_use}
                      title={component.in_use ? 'Close active work using this component before removal.' : undefined}
                      onClick={() => void props.store.changeComponent('remove', component.id)}
                    >
                      Remove
                    </Button>
                  </Show>
                  <Show when={component.in_use}>
                    <span class="rr-item__detail">Active work keeps this captured version.</span>
                  </Show>
                  <Show when={!component.compatible}>
                    <span class="rr-item__detail">Not compatible with this Developer core/platform.</span>
                  </Show>
                </div>
              </article>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}
