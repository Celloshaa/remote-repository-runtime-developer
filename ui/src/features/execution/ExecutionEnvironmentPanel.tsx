import { For, Show, createEffect, createMemo, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import type {
  ExecutionTargetConfig,
  ActiveExecutionTargetView,
  ProjectExecutionView,
  TargetReadiness,
  WslProviderAction,
} from '../../api/execution';
import type { AppStore } from '../../app/store';
import { Banner } from '../../design/composites/Banner';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';

const readinessLabels: Record<TargetReadiness, string> = {
  ready: 'Ready',
  stopped: 'Stopped',
  missing_distribution: 'Distribution not installed',
  wsl1: 'WSL 1',
  not_installed: 'WSL not installed',
  restart_required: 'Windows restart required',
  update_required: 'WSL update required',
  virtualization_unavailable: 'Virtualization unavailable',
  dependency_failure: 'Dependency needs attention',
  cannot_start: 'Distribution could not start',
  unavailable: 'Unavailable',
  unsupported: 'Unavailable on this Runner',
};

function readinessTone(readiness: TargetReadiness): 'neutral' | 'ok' | 'warn' {
  if (readiness === 'ready') return 'ok';
  if (readiness === 'stopped') return 'neutral';
  return 'warn';
}

function nativeTargetLabel(platform: string | undefined): string {
  if (platform === 'windows') return 'Windows';
  if (platform === 'linux') return 'Linux';
  if (platform === 'macos') return 'macOS';
  return 'Native host';
}

function targetLabel(target: ExecutionTargetConfig | undefined, platform?: string): string {
  if (!target) return 'Use machine default';
  return target.kind === 'native' ? nativeTargetLabel(platform) : `WSL 2 · ${target.distribution}`;
}

function activeTargetLabel(target: ActiveExecutionTargetView | undefined, platform?: string): string {
  if (!target) return 'Not open';
  if (target.kind === 'native') return nativeTargetLabel(platform);
  return `WSL 2 · ${target.distribution}`;
}

function storageWarningText(warning: ProjectExecutionView['storage_warning']): string | null {
  if (warning === 'wsl_tools_on_windows_filesystem') {
    return 'Linux tools are running against a repository stored on the Windows filesystem. This is supported, but cross-filesystem I/O may be slower.';
  }
  if (warning === 'windows_tools_on_wsl_filesystem') {
    return 'Windows tools are running against a repository stored in the WSL filesystem. This is supported, but cross-filesystem I/O may be slower.';
  }
  return null;
}

function RecoveryActions(props: {
  store: AppStore;
  readiness: TargetReadiness;
  distribution?: string;
}): JSX.Element {
  const state = props.store.state;
  const busy = () => state.executionEnvironmentConnection === 'mutating';
  const run = (action: WslProviderAction): void => {
    void props.store.runExecutionProviderAction(action);
  };
  const convert = (): void => {
    if (!props.distribution) return;
    if (!window.confirm(
      `Convert ${props.distribution} to WSL 2? Microsoft recommends backing up large projects before conversion because it can take time and can fail.`,
    )) return;
    run({ action: 'convert_distribution', distribution: props.distribution });
  };

  return <div class="rr-item__actions rr-execution-actions">
    <Show when={props.readiness === 'not_installed'}>
      <Button
        variant="primary"
        disabled={busy()}
        onClick={() => {
          if (window.confirm('Install Windows Subsystem for Linux? Windows will request administrator approval and may require a Windows restart.')) {
            run({ action: 'install_wsl' });
          }
        }}
      >Install WSL</Button>
    </Show>
    <Show when={props.readiness === 'stopped' && props.distribution}>
      <Button variant="primary" disabled={busy()} onClick={() => run({ action: 'start_distribution', distribution: props.distribution! })}>Start distribution</Button>
      <Button disabled={busy()} onClick={() => run({ action: 'open_distribution', distribution: props.distribution! })}>Open distribution</Button>
    </Show>
    <Show when={props.readiness === 'wsl1' && props.distribution}>
      <Button variant="primary" disabled={busy()} onClick={convert}>Convert to WSL 2</Button>
    </Show>
    <Show when={props.readiness === 'update_required'}>
      <Button variant="primary" disabled={busy()} onClick={() => run({ action: 'update_wsl' })}>Update WSL</Button>
    </Show>
    <Show when={props.readiness === 'virtualization_unavailable'}>
      <Button variant="primary" disabled={busy()} onClick={() => run({ action: 'open_windows_features' })}>Open Windows Features</Button>
    </Show>
    <Show when={props.readiness === 'dependency_failure' && props.distribution}>
      <Button variant="primary" disabled={busy()} onClick={() => run({ action: 'open_distribution', distribution: props.distribution! })}>Open distribution</Button>
    </Show>
    <Show when={(props.readiness === 'unavailable' || props.readiness === 'restart_required') && !busy()}>
      <Button onClick={() => void props.store.loadExecutionEnvironment()}>Refresh status</Button>
    </Show>
  </div>;
}

function WslSetup(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const provider = () => state.executionEnvironment?.wsl;
  const [onlineChoice, setOnlineChoice] = createSignal('');

  createEffect(() => {
    const online = provider()?.online_distributions ?? [];
    if (online.length > 0 && !online.includes(onlineChoice())) setOnlineChoice(online[0]);
  });

  const installSelected = (): void => {
    const distribution = onlineChoice();
    if (distribution) void props.store.runExecutionProviderAction({ action: 'install_distribution', distribution });
  };

  return <section class="rr-execution-section" aria-labelledby="wsl-readiness-title">
    <div class="rr-execution-section__head">
      <div>
        <h4 id="wsl-readiness-title">WSL readiness</h4>
        <p class="rr-panel__hint">Developer reads Windows WSL state on demand. Stopped distributions are never started just to inspect them.</p>
      </div>
      <Button disabled={state.executionEnvironmentConnection === 'mutating'} onClick={() => void props.store.loadExecutionEnvironment()}>Refresh</Button>
    </div>

    <Show when={provider()}>{wsl => <>
      <div class="rr-status-line">
        <strong>Provider</strong>
        <Badge tone={wsl().state === 'ready' ? 'ok' : wsl().state === 'unsupported' ? 'neutral' : 'warn'}>
          {wsl().state.replaceAll('_', ' ')}
        </Badge>
      </div>
      <Show when={wsl().message}><p class="rr-field__hint" role={wsl().state === 'ready' ? 'status' : 'alert'}>{wsl().message}</p></Show>

      <Show when={wsl().state === 'not_installed'}>
        <RecoveryActions store={props.store} readiness="not_installed" />
      </Show>
      <Show when={wsl().state === 'restart_required'}>
        <Banner tone="warn" text="Restart Windows to finish the WSL operating-system change, then return here and refresh. Developer will not restart Windows for you." />
        <RecoveryActions store={props.store} readiness="restart_required" />
      </Show>
      <Show when={wsl().state === 'update_required'}>
        <RecoveryActions store={props.store} readiness="update_required" />
      </Show>
      <Show when={wsl().state === 'virtualization_unavailable'}>
        <p class="rr-field__hint">WSL 2 requires Virtual Machine Platform and hardware virtualization. Enable the Windows feature and, if necessary, virtualization in firmware/BIOS.</p>
        <RecoveryActions store={props.store} readiness="virtualization_unavailable" />
      </Show>

      <Show when={(wsl().online_distributions ?? []).length > 0}>
        <div class="rr-row rr-execution-install-row">
          <label class="rr-field">
            <span class="rr-field__label">Available distribution</span>
            <select name="wsl-install-distribution" class="rr-select" value={onlineChoice()} onChange={event => setOnlineChoice(event.currentTarget.value)}>
              <For each={wsl().online_distributions ?? []}>{name => <option value={name}>{name}</option>}</For>
            </select>
          </label>
          <Button variant="primary" disabled={!onlineChoice() || state.executionEnvironmentConnection === 'mutating'} onClick={installSelected}>Install distribution</Button>
        </div>
        <p class="rr-field__hint">Installation is provider-owned and visible. After it finishes, open the distribution once to complete Linux user setup.</p>
      </Show>

      <Show when={wsl().distributions.length > 0}>
        <div class="rr-execution-distros" aria-label="Installed WSL distributions">
          <For each={wsl().distributions}>{distribution =>
            <div class="rr-item rr-execution-distro">
              <div class="rr-item__main">
                <div class="rr-item__actions">
                  <strong>{distribution.name}</strong>
                  <Badge tone={readinessTone(distribution.readiness)}>{readinessLabels[distribution.readiness]}</Badge>
                </div>
                <span class="rr-item__detail">{distribution.state} · WSL {distribution.version}</span>
                <Show when={distribution.message}><span class="rr-field__hint">{distribution.message}</span></Show>
              </div>
              <RecoveryActions store={props.store} readiness={distribution.readiness} distribution={distribution.name} />
              <Show when={distribution.readiness === 'ready'}>
                <Button disabled={state.executionEnvironmentConnection === 'mutating'} onClick={() => void props.store.runExecutionProviderAction({ action: 'open_distribution', distribution: distribution.name })}>Open</Button>
              </Show>
            </div>
          }</For>
        </div>
      </Show>
    </>}</Show>
  </section>;
}

export function ExecutionEnvironmentPanel(props: { store: AppStore; project?: string }): JSX.Element {
  const state = props.store.state;
  const snapshot = () => state.executionEnvironment;
  const project = createMemo(() => snapshot()?.projects.find(item => item.project === props.project));
  const [mode, setMode] = createSignal<'inherit' | 'native' | 'wsl'>('native');
  const [distribution, setDistribution] = createSignal('');

  const distributionOptions = createMemo(() => {
    const installed = snapshot()?.wsl.distributions.map(item => item.name) ?? [];
    const online = snapshot()?.wsl.online_distributions ?? [];
    return [...new Set([...installed, ...online])];
  });

  createEffect(() => {
    const current = props.project ? project()?.execution_override : snapshot()?.machine_default;
    if (props.project && !current) {
      setMode('inherit');
      const effective = project()?.effective_target;
      if (effective?.kind === 'wsl') setDistribution(effective.distribution);
      return;
    }
    if (current?.kind === 'wsl') {
      setMode('wsl');
      setDistribution(current.distribution);
    } else if (current?.kind === 'native') {
      setMode('native');
    }
  });

  createEffect(() => {
    if (mode() === 'wsl' && !distribution() && distributionOptions().length > 0) {
      setDistribution(distributionOptions()[0]);
    }
  });

  const save = (): void => {
    if (mode() === 'wsl' && !distribution()) return;
    const target: ExecutionTargetConfig | undefined = mode() === 'inherit'
      ? undefined
      : mode() === 'native'
        ? { kind: 'native' }
        : { kind: 'wsl', distribution: distribution() };
    if (props.project) void props.store.saveProjectExecutionTarget(props.project, target);
    else if (target) void props.store.saveMachineExecutionTarget(target);
  };

  const effectiveDistribution = (): string | undefined => {
    const effective = project()?.effective_target;
    return effective?.kind === 'wsl' ? effective.distribution : undefined;
  };
  const ownsRuntimeLease = (): boolean => {
    const current = project();
    return Boolean(current && state.repository?.repository === current.repository);
  };
  const disabled = () => state.executionEnvironmentConnection === 'mutating';

  return <section class="rr-panel rr-execution-panel" aria-labelledby={props.project ? 'repository-execution-title' : 'machine-execution-title'}>
    <div class="rr-panel__head">
      <div>
        <h3 class="rr-panel__title" id={props.project ? 'repository-execution-title' : 'machine-execution-title'}>Execution environment</h3>
        <p class="rr-panel__hint">
          {props.project
            ? 'Choose where new runtime leases for this repository execute. Running jobs keep the target captured when they started.'
            : 'Default for repositories that do not have their own override. Developer Agent, credentials and Cloudflare remain native to the host.'}
        </p>
      </div>
      <Button disabled={disabled()} onClick={() => void props.store.loadExecutionEnvironment()}>Refresh</Button>
    </div>
    <div class="rr-panel__body">
      <Show when={state.executionEnvironmentConnection === 'loading' && !snapshot()}>
        <div class="rr-execution-skeleton" role="status" aria-label="Loading execution environment">
          <span></span><span></span><span></span>
        </div>
      </Show>
      <Show when={state.executionEnvironmentError}>
        <Banner tone="error" text={state.executionEnvironmentError!} />
      </Show>
      <Show when={state.executionEnvironmentAction && !state.executionEnvironmentAction.accepted && state.executionEnvironmentAction.message}>
        <Banner
          tone="error"
          text={(state.executionEnvironmentAction?.state ? readinessLabels[state.executionEnvironmentAction.state] + ': ' : '') + state.executionEnvironmentAction!.message}
        />
      </Show>
      <Show when={state.executionEnvironmentAction?.accepted && state.executionEnvironmentAction.message}>
        <Banner tone={state.executionEnvironmentAction?.restart_may_be_required ? 'warn' : 'notice'} text={state.executionEnvironmentAction!.message} />
      </Show>

      <Show when={snapshot()}>{current => <>
        <Show when={!current().capabilities.native}>
          <Banner tone="notice" text={`Native execution is unavailable on this Runner (${current().platform}).`} />
        </Show>

        <div class="rr-row rr-execution-controls">
          <label class="rr-field">
            <span class="rr-field__label">{props.project ? 'Repository setting' : 'Machine default'}</span>
            <select
              name={props.project ? 'repository-execution-mode' : 'machine-execution-mode'}
              class="rr-select"
              value={mode()}
              disabled={disabled() || !current().capabilities.native}
              onChange={event => setMode(event.currentTarget.value as 'inherit' | 'native' | 'wsl')}
            >
              <Show when={props.project}><option value="inherit">Use machine default</option></Show>
              <Show when={current().capabilities.native}><option value="native">{nativeTargetLabel(current().platform)}</option></Show>
              <Show when={current().capabilities.wsl}><option value="wsl">WSL 2</option></Show>
            </select>
          </label>
          <Show when={mode() === 'wsl' && current().capabilities.wsl}>
            <label class="rr-field">
              <span class="rr-field__label">WSL distribution</span>
              <select
                name={props.project ? 'repository-wsl-distribution' : 'machine-wsl-distribution'}
                class="rr-select"
                value={distribution()}
                disabled={disabled() || !current().capabilities.wsl}
                onChange={event => setDistribution(event.currentTarget.value)}
              >
                <Show when={!distributionOptions().length}><option value="">No distribution available</option></Show>
                <For each={distributionOptions()}>{name => <option value={name}>{name}</option>}</For>
              </select>
            </label>
          </Show>
          <Button
            variant="primary"
            disabled={disabled() || !current().capabilities.native || (mode() === 'wsl' && (!current().capabilities.wsl || !distribution()))}
            onClick={save}
          >Save</Button>
        </div>

        <Show when={project()}>{repo => <>
          <div class="rr-execution-current" aria-label="Repository execution status">
            <div><span class="rr-field__label">Effective target</span><strong>{targetLabel(repo().effective_target, current().platform)}</strong></div>
            <div><span class="rr-field__label">Readiness</span><Badge tone={readinessTone(repo().readiness)}>{readinessLabels[repo().readiness]}</Badge></div>
            <div><span class="rr-field__label">Runtime lease</span><strong>{repo().active_lease ? activeTargetLabel(repo().active_target, current().platform) : 'Not open'}</strong></div>
          </div>
          <Show when={repo().readiness_message}><p class="rr-field__hint" role={repo().readiness === 'ready' ? 'status' : 'alert'}>{repo().readiness_message}</p></Show>
          <Show when={storageWarningText(repo().storage_warning)}>{text => <Banner tone="warn" text={text()!} />}</Show>
          <Show when={current().capabilities.wsl_setup}>
            <RecoveryActions store={props.store} readiness={repo().readiness} distribution={effectiveDistribution()} />
          </Show>
          <Show when={current().capabilities.wsl_setup && repo().readiness === 'missing_distribution' && effectiveDistribution()}>
            <Button
              variant="primary"
              disabled={disabled()}
              onClick={() => void props.store.runExecutionProviderAction({ action: 'install_distribution', distribution: effectiveDistribution()! })}
            >Install {effectiveDistribution()}</Button>
          </Show>
          <Show when={repo().requires_reopen}>
            <Banner tone="warn" text="The saved target differs from this repository's open runtime. Existing running jobs stay on their captured target." />
            <div class="rr-item__actions">
              <Show when={repo().active_lease && repo().running_jobs === 0 && ownsRuntimeLease()}>
                <Button variant="primary" disabled={disabled()} onClick={() => void props.store.reopenWorkspaceRuntime()}>Reopen runtime now</Button>
              </Show>
              <span class="rr-field__hint">
                {repo().running_jobs > 0
                  ? 'Apply later. Reopen becomes available after managed jobs finish; Developer never moves or stops them to apply a target change.'
                  : repo().active_lease && !ownsRuntimeLease()
                    ? 'Apply later. This browser tab does not hold the open runtime lease handle, so it cannot close that runtime. Reopen it from the tab that opened the lease; Developer will not force-close it.'
                    : 'Apply later by closing and reopening the runtime. Developer does not restart the app or Agent.'}
              </span>
            </div>
          </Show>
          <Show when={repo().running_jobs > 0}>
            <p class="rr-field__hint"><strong>{repo().running_jobs}</strong> managed {repo().running_jobs === 1 ? 'job is' : 'jobs are'} running. {repo().requires_reopen ? 'They will continue on the target captured when they started.' : 'Changing future target settings will not move them.'}</p>
          </Show>
        </>}</Show>

        <Show when={!props.project}>
          <div class="rr-status-line">
            <span class="rr-field__label">Current machine default</span>
            <strong>{targetLabel(current().machine_default, current().platform)}</strong>
          </div>
          <Show when={current().capabilities.wsl_setup}><WslSetup store={props.store} /></Show>
        </Show>
      </>}</Show>
    </div>
  </section>;
}

export function ExecutionEnvironmentSummary(props: { store: AppStore; project: string }): JSX.Element {
  const item = createMemo(() => props.store.state.executionEnvironment?.projects.find(project => project.project === props.project));
  return <Show when={item()}>{execution =>
    <div class="rr-execution-summary">
      <div>
        <span class="rr-field__label">Execution environment</span>
        <strong>{targetLabel(execution().effective_target, props.store.state.executionEnvironment?.platform)}</strong>
      </div>
      <Badge tone={readinessTone(execution().readiness)}>{readinessLabels[execution().readiness]}</Badge>
      <Button onClick={() => props.store.navigate('repository-settings')}>Manage</Button>
    </div>
  }</Show>;
}
