import { For, Match, Show, Switch, createMemo, onMount } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import type { OnboardingRequirements, OnboardingStep } from '../../api/onboarding';
import { desktopAvailable } from '../../app/desktop';
import { Button } from '../../design/primitives/Button';
import { Badge } from '../../design/primitives/Badge';
import { WorkspacePanel } from '../workspace/WorkspacePanel';
import { ExecutionEnvironmentPanel } from '../execution/ExecutionEnvironmentPanel';
import { ComponentsPanel } from '../machine/ComponentsPanel';
import { NetworkProxyPanel } from '../machine/NetworkProxyPanel';
import { requiredComponentsReady as componentsReady } from '../../api/components';

const STEPS: Array<{ id: OnboardingStep; label: string }> = [
  { id: 'network', label: 'Network' },
  { id: 'cloudflare', label: 'Cloudflare' },
  { id: 'github', label: 'GitHub' },
  { id: 'workspace', label: 'Workspace' },
  { id: 'components', label: 'Components' },
  { id: 'review', label: 'Review' },
];

const EMPTY_REQUIREMENTS: OnboardingRequirements = {
  network_ready: false,
  cloudflare_credential_ready: false,
  remote_configured: false,
  github_credential_ready: false,
  workspace_ready: false,
  components_ready: false,
};

function executionLabel(store: AppStore): string {
  const snapshot = store.state.executionEnvironment;
  if (!snapshot) return 'Not loaded';
  const target = snapshot.machine_default;
  if (target.kind === 'wsl') return `WSL 2 · ${target.distribution}`;
  if (snapshot.platform === 'windows') return 'Windows PowerShell';
  return snapshot.platform === 'linux' ? 'Linux' : 'Native host';
}

export function SetupWizard(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const requirements = createMemo(() => state.onboarding?.requirements ?? EMPTY_REQUIREMENTS);

  onMount(() => {
    void props.store.loadNetworkSettings();
    if (requirements().github_credential_ready) {
      void props.store.listProjects();
      void props.store.loadExecutionEnvironment();
    }
    if (requirements().workspace_ready) void props.store.loadComponents();
  });

  const current = createMemo<OnboardingStep>(() => state.onboarding?.step === 'ready'
    ? 'review' : state.onboarding?.step ?? 'network');
  const requiredComponentsReady = createMemo(() => requirements().components_ready
    && !state.componentsError
    && componentsReady(state.components));
  const currentIndex = createMemo(() => Math.max(0, STEPS.findIndex(step => step.id === current())));

  const completed = (step: OnboardingStep): boolean => {
    const req = requirements();
    switch (step) {
      case 'network': return req.network_ready;
      case 'cloudflare': return req.cloudflare_credential_ready && req.remote_configured;
      case 'github': return req.github_credential_ready;
      case 'workspace': return req.workspace_ready;
      case 'components': return req.components_ready;
      case 'review': return Boolean(state.onboarding?.completed);
      case 'ready': return Boolean(state.onboarding?.completed);
    }
  };

  const locked = (step: OnboardingStep): boolean => {
    const req = requirements();
    switch (step) {
      case 'network': return false;
      case 'cloudflare': return !req.network_ready;
      case 'github': return !(req.cloudflare_credential_ready && req.remote_configured);
      case 'workspace': return !req.github_credential_ready;
      case 'components': return !req.workspace_ready;
      case 'review': return !req.components_ready;
      case 'ready': return !req.components_ready;
    }
  };

  const stepStatus = (step: OnboardingStep): string => {
    if (completed(step)) return 'Complete';
    if (locked(step)) return 'Cannot start yet';
    if (current() === step) return 'In progress';
    return 'Ready';
  };

  const canContinue = createMemo(() => {
    const req = requirements();
    switch (current()) {
      case 'network':
        return req.network_ready && Boolean(state.networkSettings) && !state.networkError;
      case 'cloudflare':
        return req.cloudflare_credential_ready && req.remote_configured;
      case 'github':
        return req.github_credential_ready;
      case 'workspace':
        return Boolean(req.workspace_ready && state.repositoryRoot && state.executionEnvironment
          && (state.executionEnvironment.machine_default.kind !== 'wsl'
            || (state.executionEnvironment.wsl.state === 'ready'
              && state.executionEnvironment.wsl.distributions.some(distribution =>
                state.executionEnvironment?.machine_default.kind === 'wsl'
                && distribution.name === state.executionEnvironment.machine_default.distribution
                && ['ready', 'stopped'].includes(distribution.readiness)))));
      case 'components':
        return requiredComponentsReady();
      case 'review':
        return req.network_ready
          && req.cloudflare_credential_ready
          && req.remote_configured
          && req.github_credential_ready
          && req.workspace_ready
          && requiredComponentsReady();
      default:
        return false;
    }
  });

  const prepareStep = async (step: OnboardingStep): Promise<void> => {
    if (step === 'network') await props.store.loadNetworkSettings();
    if (step === 'github') await props.store.listProjects();
    if (step === 'workspace') {
      await Promise.all([props.store.listProjects(), props.store.loadExecutionEnvironment()]);
    }
    if (step === 'components') await props.store.loadComponents();
  };

  const move = async (next: OnboardingStep, complete?: OnboardingStep): Promise<void> => {
    const changed = await props.store.updateOnboardingState({
      step: next,
      ...(state.onboarding?.completed ? { completed: false } : {}),
      ...(complete ? { complete_step: complete } : {}),
    });
    if (changed) await prepareStep(next);
  };

  const advance = async (): Promise<void> => {
    const index = currentIndex();
    const step = STEPS[index]?.id ?? 'network';
    if (step === 'review') {
      await props.store.updateOnboardingState({ complete_step: 'review', completed: true });
      return;
    }
    const next = STEPS[Math.min(index + 1, STEPS.length - 1)]?.id ?? 'review';
    await move(next, step);
  };

  const back = async (): Promise<void> => {
    const index = currentIndex();
    if (index <= 0) return;
    const previous = STEPS[index - 1].id;
    await move(previous);
  };

  return (
    <div class="rr-page rr-setup">
      <header class="rr-setup__header">
        <div>
          <Badge tone="neutral">Guided setup</Badge>
          <h1>Finish setting up Developer</h1>
          <p>
            Developer unlocks each stage only after its real prerequisite is ready. Network comes first;
            remote access, GitHub, workspace, components and public verification follow in that order.
          </p>
        </div>
        <span class="rr-item__detail">
          Step {Math.min(currentIndex() + 1, STEPS.length)} of {STEPS.length} · Progress saves automatically
        </span>
      </header>

      <ol class="rr-setup__steps" aria-label="Setup progress">
        <For each={STEPS}>
          {(step, index) => (
            <li
              classList={{
                'rr-setup__step': true,
                'is-current': step.id === current(),
                'is-complete': completed(step.id),
                'is-locked': locked(step.id),
              }}
              aria-current={step.id === current() ? 'step' : undefined}
              aria-disabled={locked(step.id) ? 'true' : undefined}
            >
              <span>{completed(step.id) ? '✓' : index() + 1}</span>
              <div>
                <strong>{step.label}</strong>
                <small class="rr-item__detail">{stepStatus(step.id)}</small>
              </div>
            </li>
          )}
        </For>
      </ol>

      <Show when={state.onboardingError}>
        {(message) => <p class="rr-empty" role="alert">{message()}</p>}
      </Show>

      <main class="rr-setup__body">
        <Switch>
          <Match when={current() === 'network'}>
            <section class="rr-stack" aria-labelledby="setup-network-title">
              <div class="rr-settings-group__intro">
                <h2 id="setup-network-title">Network and proxy</h2>
                <p>
                  Set the application network path before entering credentials or contacting providers.
                  A successful HTTP response proves reachability; an authentication response such as 401 is not an offline network.
                </p>
              </div>
              <NetworkProxyPanel store={props.store} />
            </section>
          </Match>

          <Match when={current() === 'cloudflare'}>
            <section class="rr-stack" aria-labelledby="setup-cloudflare-title">
              <div class="rr-settings-group__intro">
                <h2 id="setup-cloudflare-title">Cloudflare remote access</h2>
                <p>Cloudflare credentials are owned only by Tokens & proxy. Setup checks readiness and waits for the Primary account to finish remote-access provisioning.</p>
              </div>
              <div class="rr-settings-card rr-settings-row">
                <div>
                  <strong>{requirements().cloudflare_credential_ready ? 'Cloudflare credential configured' : 'Cloudflare credential required'}</strong>
                  <span>{requirements().remote_configured
                    ? 'Primary account and remote access are configured.'
                    : 'Open Tokens & proxy to configure the Primary account and set up remote access.'}</span>
                </div>
                <Button variant="primary" onClick={() => props.store.openCredentials()}>Open Tokens & proxy</Button>
              </div>
              <Show when={!desktopAvailable()}>
                <p class="rr-item__detail">Credential editing and remote-access provisioning must be completed from Developer Desktop on the Windows host.</p>
              </Show>
            </section>
          </Match>

          <Match when={current() === 'github'}>
            <section class="rr-stack" aria-labelledby="setup-github-title">
              <div class="rr-settings-group__intro">
                <h2 id="setup-github-title">GitHub access</h2>
                <p>GitHub credentials are owned only by Tokens & proxy. Setup checks whether the validated credential is ready.</p>
              </div>
              <div class="rr-settings-card rr-settings-row">
                <div>
                  <strong>{requirements().github_credential_ready ? 'GitHub credential configured' : 'GitHub credential required'}</strong>
                  <span>{requirements().github_credential_ready
                    ? 'Repository access can use the saved owner credential.'
                    : 'Open Tokens & proxy to add and validate the GitHub token.'}</span>
                </div>
                <Button variant="primary" onClick={() => props.store.openCredentials()}>Open Tokens & proxy</Button>
              </div>
            </section>
          </Match>

          <Match when={current() === 'workspace'}>
            <section class="rr-stack" aria-labelledby="setup-workspace-title">
              <div class="rr-settings-group__intro">
                <h2 id="setup-workspace-title">Workspace and execution</h2>
                <p>
                  Choose the canonical host repository root after GitHub is ready. PowerShell and WSL operate
                  on the same files; changing execution target never moves the repository.
                </p>
              </div>
              <WorkspacePanel store={props.store} mode="storage" />
              <ExecutionEnvironmentPanel store={props.store} />
            </section>
          </Match>

          <Match when={current() === 'components'}>
            <section class="rr-stack" aria-labelledby="setup-components-title">
              <div class="rr-settings-group__intro">
                <h2 id="setup-components-title">Developer components</h2>
                <p>
                  Required capabilities install only after network, Cloudflare, GitHub and workspace are ready.
                  Verified cache is reused before any download, so repeating setup does not re-download matching artifacts.
                </p>
              </div>
              <ComponentsPanel store={props.store} />
              <Show when={!requiredComponentsReady()}>
                <p role="status">Install or repair required components before setup can be completed.</p>
              </Show>
            </section>
          </Match>

          <Match when={current() === 'review'}>
            <section class="rr-stack" aria-labelledby="setup-review-title">
              <div class="rr-settings-group__intro">
                <h2 id="setup-review-title">Review setup</h2>
                <p>
                  Required credentials, remote access, workspace and components are configured.
                  Live public connectivity is monitored after setup in Connection and does not block first-run completion.
                </p>
              </div>

              <div class="rr-setup__review">
                <div>
                  <span>Install location</span>
                  <strong><bdi dir="ltr">{state.onboarding?.install_path ?? 'Not reported'}</bdi></strong>
                </div>
                <div>
                  <span>Resume checkpoint</span>
                  <strong>{state.onboarding?.updated_at ? new Date(state.onboarding.updated_at).toLocaleString() : 'Not saved yet'}</strong>
                </div>
                <div><span>Network</span><strong>{state.networkSettings?.mode ?? 'Not loaded'}</strong></div>
                <div><span>Cloudflare</span><strong>{requirements().cloudflare_credential_ready && requirements().remote_configured ? 'Credential + remote access ready' : 'Not configured'}</strong></div>
                <div><span>GitHub</span><strong>{requirements().github_credential_ready ? 'Credential validated' : 'Not configured'}</strong></div>
                <div><span>Repository root</span><strong><bdi dir="ltr">{state.repositoryRoot ?? 'Not selected'}</bdi></strong></div>
                <div><span>Execution target</span><strong>{executionLabel(props.store)}</strong></div>
                <div>
                  <span>Components</span>
                  <strong>{requirements().components_ready ? 'Required components ready' : 'Required components incomplete'}</strong>
                </div>
              </div>
            </section>
          </Match>
        </Switch>
      </main>

      <footer class="rr-setup__footer">
        <Button
          disabled={currentIndex() === 0 || state.onboardingConnection === 'mutating'}
          onClick={() => void back()}
        >
          Previous
        </Button>
        <div class="rr-setup__footer-main">
          <Show when={!canContinue() && current() !== 'review'}>
            <span class="rr-item__detail">Complete this stage to unlock the next one.</span>
          </Show>
          <Button
            variant="primary"
            disabled={!canContinue() || state.onboardingConnection === 'mutating'}
            onClick={() => void advance()}
          >
            {current() === 'review' ? 'Verify & finish' : 'Next'}
          </Button>
        </div>
      </footer>
    </div>
  );
}
