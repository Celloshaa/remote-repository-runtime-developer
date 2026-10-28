import { For, Match, Show, Switch, createMemo, onMount } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import type { OnboardingStep } from '../../api/onboarding';
import { desktopAvailable } from '../../app/desktop';
import { Button } from '../../design/primitives/Button';
import { Badge } from '../../design/primitives/Badge';
import { WorkspacePanel } from '../workspace/WorkspacePanel';
import { ExecutionEnvironmentPanel } from '../execution/ExecutionEnvironmentPanel';
import { ComponentsPanel } from '../machine/ComponentsPanel';
import { CloudflareOnboardingPanel } from '../machine/CloudflareOnboardingPanel';
import { requiredComponentsReady as componentsReady } from '../../api/components';
import { modelConnectivityReady } from '../../app/manageSurface';

const STEPS: Array<{ id: OnboardingStep; label: string }> = [
  { id: 'workspace', label: 'Workspace' },
  { id: 'github', label: 'GitHub' },
  { id: 'components', label: 'Components' },
  { id: 'cloudflare', label: 'Cloudflare' },
  { id: 'review', label: 'Review' },
];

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

  onMount(() => {
    void props.store.listProjects();
    void props.store.loadExecutionEnvironment();
    void props.store.loadComponents();
    void props.store.loadConnectionHealth(true);
  });

  const current = createMemo<OnboardingStep>(() => state.onboarding?.step === 'ready'
    ? 'review' : state.onboarding?.step ?? 'workspace');
  const publicReady = createMemo(() => !state.connectionHealthError
    && modelConnectivityReady(state.connectionHealth, state.selectedRunner));
  const requiredComponentsReady = createMemo(() => !state.componentsError && componentsReady(state.components));
  const currentIndex = createMemo(() => Math.max(0, STEPS.findIndex(step => step.id === current())));
  const completed = (step: OnboardingStep): boolean =>
    Boolean(state.onboarding?.completed_steps.includes(step));

  const canContinue = createMemo(() => {
    switch (current()) {
      case 'workspace':
        return Boolean(state.repositoryRoot && state.executionEnvironment
          && (state.executionEnvironment.machine_default.kind !== 'wsl'
            || (state.executionEnvironment.wsl.state === 'ready'
              && state.executionEnvironment.wsl.distributions.some(distribution =>
                state.executionEnvironment?.machine_default.kind === 'wsl'
                && distribution.name === state.executionEnvironment.machine_default.distribution
                && ['ready', 'stopped'].includes(distribution.readiness)))));
      case 'components':
        return requiredComponentsReady();
      case 'review':
        return requiredComponentsReady() && publicReady() && state.connectionHealthConnection !== 'loading';
      default:
        return true;
    }
  });

  const move = async (next: OnboardingStep, complete?: OnboardingStep): Promise<void> => {
    await props.store.updateOnboardingState({
      step: next,
      ...(state.onboarding?.completed ? { completed: false } : {}),
      ...(complete ? { complete_step: complete } : {}),
    });
  };

  const advance = async (): Promise<void> => {
    const index = currentIndex();
    const step = STEPS[index]?.id ?? 'workspace';
    if (step === 'review') {
      await props.store.updateOnboardingState({
        complete_step: 'review',
        completed: true,
      });
      return;
    }
    const next = STEPS[Math.min(index + 1, STEPS.length - 1)]?.id ?? 'review';
    await move(next, step);
  };

  const back = async (): Promise<void> => {
    const index = currentIndex();
    if (index <= 0) return;
    await move(STEPS[index - 1].id);
  };

  return (
    <div class="rr-page rr-setup">
      <header class="rr-setup__header">
        <div>
          <Badge tone="neutral">Local setup controls</Badge>
          <h1>Finish setting up Developer</h1>
          <p>
            Choose where repositories live, how repository work executes, and which integrations
            this machine should use. Closing Developer is safe; this setup resumes from the same step.
          </p>
        </div>
        <span class="rr-item__detail">Step {Math.min(currentIndex() + 1, STEPS.length)} of {STEPS.length}</span>
      </header>

      <ol class="rr-setup__steps" aria-label="Setup progress">
        <For each={STEPS}>
          {(step, index) => (
            <li
              classList={{
                'rr-setup__step': true,
                'is-current': step.id === current(),
                'is-complete': completed(step.id),
              }}
              aria-current={step.id === current() ? 'step' : undefined}
            >
              <span>{completed(step.id) ? '✓' : index() + 1}</span>
              <strong>{step.label}</strong>
            </li>
          )}
        </For>
      </ol>

      <Show when={state.onboardingError}>
        {(message) => <p class="rr-empty" role="alert">{message()}</p>}
      </Show>

      <main class="rr-setup__body">
        <Switch>
          <Match when={current() === 'workspace'}>
            <section class="rr-stack" aria-labelledby="setup-workspace-title">
              <div class="rr-settings-group__intro">
                <h2 id="setup-workspace-title">Workspace and execution</h2>
                <p>
                  Pick the canonical Windows repository root first. PowerShell and WSL both operate
                  on these same files; WSL translates the Windows path and may have slower cross-filesystem I/O.
                </p>
              </div>
              <WorkspacePanel store={props.store} mode="storage" />
              <ExecutionEnvironmentPanel store={props.store} />
            </section>
          </Match>

          <Match when={current() === 'github'}>
            <section class="rr-stack" aria-labelledby="setup-github-title">
              <div class="rr-settings-group__intro">
                <h2 id="setup-github-title">GitHub access and initial repositories</h2>
                <p>
                  Optional. Validate a token into the Runner vault; accessible repository metadata loads
                  automatically so you can select one or more repositories to clone into the canonical Windows root.
                </p>
              </div>
              <WorkspacePanel store={props.store} mode="github" />
            </section>
          </Match>

          <Match when={current() === 'components'}>
            <section class="rr-stack" aria-labelledby="setup-components-title">
              <div class="rr-settings-group__intro">
                <h2 id="setup-components-title">Developer components</h2>
                <p>
                  Required capabilities are selected and cannot be deselected. Install them before continuing;
                  optional components remain your choice. Browser and file tools use this same component lifecycle.
                </p>
              </div>
              <ComponentsPanel store={props.store} />
              <Show when={!requiredComponentsReady()}><p role="status">Install or repair required components before continuing. Host file tools, Browser, code intelligence, planning and interactive terminal must remain available.</p></Show>
            </section>
          </Match>

          <Match when={current() === 'cloudflare'}>
            <section class="rr-stack" aria-labelledby="setup-cloudflare-title">
              <div class="rr-settings-group__intro">
                <h2 id="setup-cloudflare-title">Remote access</h2>
                <p>
                  Required for model connectivity. Named profiles let you keep
                  multiple verified accounts while exactly one profile controls the active Tunnel.
                </p>
              </div>
              <CloudflareOnboardingPanel store={props.store} />
              <Show when={!desktopAvailable()}>
                <p class="rr-item__detail">
                  Provisioning is performed from Developer Desktop. The same shared setup state remains
                  visible Online; return here on the Windows machine to configure the required public path.
                </p>
              </Show>
            </section>
          </Match>

          <Match when={current() === 'review'}>
            <section class="rr-stack" aria-labelledby="setup-review-title">
              <div class="rr-settings-group__intro">
                <h2 id="setup-review-title">Review and verify</h2>
                <p>
                  Review the non-secret machine state. Finish runs a focused connection-health check;
                  tokens and protected credentials are never echoed here.
                </p>
              </div>

              <div class="rr-setup__review">
                <div>
                  <span>Install path</span>
                  <strong><bdi dir="ltr">{state.onboarding?.install_path ?? 'Current Developer location'}</bdi></strong>
                </div>
                <div>
                  <span>Repository root</span>
                  <strong><bdi dir="ltr">{state.repositoryRoot ?? 'Not selected'}</bdi></strong>
                </div>
                <div>
                  <span>Execution target</span>
                  <strong>{executionLabel(props.store)}</strong>
                </div>
                <div>
                  <span>GitHub</span>
                  <strong>{state.githubCredentialConfigured ? 'Credential configured' : 'Not configured'}</strong>
                </div>
                <div>
                  <span>Components</span>
                  <strong>
                    {state.components
                      ? `${state.components.components.filter(item => item.installed_version).length} installed · ${state.components.update_count} update(s)`
                      : 'Not loaded'}
                  </strong>
                </div>
                <div>
                  <span>Public model connection</span>
                  <strong>
                    {state.connectionHealth?.remote_configured
                      ? publicReady() ? 'Verified' : 'Configured; verification required'
                      : 'Required; not configured'}
                  </strong>
                </div>
                <div>
                  <span>Connection health</span>
                  <strong>
                    {state.connectionHealthConnection === 'loading'
                      ? 'Checking…'
                      : state.connectionHealth
                        ? 'Observed'
                        : 'Not checked'}
                  </strong>
                </div>
              </div>

              <Show when={!publicReady()}>
                <p class="rr-empty" role="alert">
                  {state.connectionHealthError ?? 'Public model connectivity is not verified. Configure the Cloudflare step, then retry verification. Local Agent availability alone cannot finish setup.'}
                </p>
                <For each={['edge', 'tunnel', 'agent', 'auth', 'mcp', 'network'] as const}>
                  {(key) => <p class="rr-item__detail">{key}: {state.connectionHealth?.layers[key]?.message ?? 'Not verified'}</p>}
                </For>
              </Show>

              <Button
                disabled={state.connectionHealthConnection === 'loading'}
                onClick={() => void props.store.loadConnectionHealth()}
              >
                Verify connection health
              </Button>
            </section>
          </Match>
        </Switch>
      </main>

      <footer class="rr-setup__footer">
        <Button
          disabled={currentIndex() === 0 || state.onboardingConnection === 'mutating'}
          onClick={() => void back()}
        >
          Back
        </Button>
        <div class="rr-setup__footer-main">
          <Show when={current() === 'github'}>
            <span class="rr-item__detail">This step is optional and can be changed later from Settings.</span>
          </Show>
          <Button
            variant="primary"
            disabled={!canContinue() || state.onboardingConnection === 'mutating'}
            onClick={() => void advance()}
          >
            {current() === 'review' ? 'Verify & finish' : 'Continue'}
          </Button>
        </div>
      </footer>
    </div>
  );
}
