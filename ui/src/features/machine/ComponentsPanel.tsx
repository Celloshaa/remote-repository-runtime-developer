import { For, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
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

  return (
    <div class="rr-stack" aria-label="Developer components">
      <div class="rr-item__actions">
        <Button disabled={busy()} onClick={() => void props.store.loadComponents()}>
          Refresh local inventory
        </Button>
        <Button
          disabled={busy() || !state.components}
          onClick={() => void props.store.changeComponent('install-selected')}
        >
          Install selected
        </Button>
      </div>

      <p class="rr-item__detail">Install components from local offline bundles or use compatible system tools. No component server or automatic update check is required.</p>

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
              ? `${state.components!.update_count} packaged version(s) available`
              : 'Required components installed'}
          </Badge>
          <Badge>Catalog {state.components!.catalog_version ?? 'baseline'}</Badge>
          <Badge>Core {state.components!.core_version}</Badge>
        </div>

        <div class="rr-stack">
          <For each={state.components?.components ?? []}>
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
                  <span>
                    {component.management === 'system'
                      ? 'Compatible system installation'
                      : component.management === 'developer'
                        ? 'Developer-managed'
                        : component.source}
                  </span>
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
                      Install packaged version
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
