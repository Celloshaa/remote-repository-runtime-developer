import { For, Show, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import { Dialog } from '../../design/composites/Dialog';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import { TextInput } from '../../design/primitives/TextInput';
import { McpServersPanel } from './McpServersPanel';
import type { AppStore } from '../../app/store';

type Skill = NonNullable<AppStore['state']['capabilities']>['skills'][number];
type SkillAction = 'update' | 'enable' | 'disable' | 'set-default' | 'uninstall';

function actionAllowed(skill: Skill, action: SkillAction): boolean {
  return skill.allowed_actions.some((candidate) => candidate === action);
}

function blockedReason(skill: Skill, action: SkillAction): string {
  return skill.blocked_actions?.find((blocked) => blocked.action === action)?.reason ?? '';
}

function provenanceSummary(skill: Skill): string {
  const provenance = skill.provenance;
  if (provenance.kind === 'declared') {
    const source = provenance.source_url
      ? `Declared source: ${provenance.source_url}`
      : 'Declared source unavailable';
    const version = provenance.version ? `Declared version: ${provenance.version}` : '';
    return [source, version].filter(Boolean).join(' · ');
  }
  return provenance.kind === 'release'
    ? 'Release-managed Skill'
    : 'Existing unmanaged Skill';
}

function packageHash(skill: Skill): string {
  return skill.provenance.package_sha256 ?? '';
}

function lifecycleLabel(skill: Skill): string {
  switch (skill.lifecycle_class) {
    case 'system': return 'System';
    case 'core': return 'Core';
    case 'imported': return 'Imported';
    default: return 'Unmanaged';
  }
}

export function CapabilitiesPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const [packageMode, setPackageMode] = createSignal<'install' | 'update'>('install');
  const [name, setName] = createSignal('');
  const [sourcePath, setSourcePath] = createSignal('');
  const [sourceUrl, setSourceUrl] = createSignal('');
  const [version, setVersion] = createSignal('');
  const [skillFilter, setSkillFilter] = createSignal('');
  const [uninstallName, setUninstallName] = createSignal<string | null>(null);
  const [uninstallConfirmation, setUninstallConfirmation] = createSignal('');
  const [targetProject, setTargetProject] = createSignal(
    state.projects?.find(project => project.visible)?.name ?? state.projects?.[0]?.name ?? '',
  );

  const capabilitiesBusy = () =>
    state.capabilitiesConnection === 'loading' || state.capabilitiesConnection === 'mutating';

  const packageReady = () =>
    name().trim().length > 0
    && sourcePath().trim().length > 0
    && sourceUrl().trim().length > 0
    && version().trim().length > 0;

  const uninstallSkill = () =>
    state.capabilities?.skills.find((skill) => skill.name === uninstallName()) ?? null;

  function resetPackageForm(): void {
    setPackageMode('install');
    setName('');
    setSourcePath('');
    setSourceUrl('');
    setVersion('');
  }

  function beginUpdate(skill: Skill): void {
    setPackageMode('update');
    setName(skill.name);
    setSourcePath('');
    setSourceUrl(skill.provenance.source_url ?? '');
    setVersion(skill.provenance.version ?? '');
  }

  async function savePackage(): Promise<void> {
    if (!packageReady()) return;
    const common = {
      name: name().trim(),
      runner_source_path: sourcePath().trim(),
      source_url: sourceUrl().trim(),
      version: version().trim(),
    };
    const ok = packageMode() === 'update'
      ? await props.store.changeCapability({ action: 'update', ...common }, targetProject())
      : await props.store.changeCapability({ action: 'install', ...common }, targetProject());
    if (ok) resetPackageForm();
  }

  function beginUninstall(skill: Skill): void {
    setUninstallName(skill.name);
    setUninstallConfirmation('');
  }

  function cancelUninstall(): void {
    setUninstallName(null);
    setUninstallConfirmation('');
  }

  async function confirmUninstall(): Promise<void> {
    const skill = uninstallSkill();
    if (!skill || uninstallConfirmation() !== skill.name) return;
    const ok = await props.store.changeCapability({ action: 'uninstall', name: skill.name }, targetProject());
    if (ok) cancelUninstall();
  }

  return (
    <div class="rr-stack">
      <Panel
        title="Capability scope"
        hint="MCP providers are configured and enabled for the whole Runner. Choose a repository below for provider tests and repository-specific Skill actions."
      >
        <label class="rr-field">
          <span class="rr-field__label">Repository for tests and Skills</span>
          <select
            class="rr-select"
            value={targetProject()}
            disabled={capabilitiesBusy() || !state.projects?.length}
            onChange={event => setTargetProject(event.currentTarget.value)}
          >
            <Show when={!state.projects?.length}><option value="">Add a repository to run provider tests</option></Show>
            <For each={state.projects ?? []}>
              {project => <option value={project.name}>{project.name}{project.visible ? '' : ' · hidden from model'}</option>}
            </For>
          </select>
          <span class="rr-field__hint">Provider configuration does not require a repository. Tests use the chosen repository and its execution environment.</span>
        </label>
      </Panel>

      <McpServersPanel store={props.store} targetProject={targetProject} />

      <Panel
        title="Skills"
        hint="Every known Skill remains visible in one Runner-global inventory. Colored scope chips show Global or the exact repositories where each Skill applies."
        actions={
          <Button disabled={capabilitiesBusy()} onClick={() => void props.store.loadCapabilities()}>
            Refresh
          </Button>
        }
      >
        <Show when={state.capabilities}>
          {(snapshot) => (
            <>
              <div class={snapshot().lease_active ? 'rr-banner rr-banner--warn' : 'rr-banner rr-banner--notice'}>
                <p class="rr-banner__text">
                  {snapshot().lease_active
                    ? 'Active work keeps its captured Skills. End current work sessions before applying changed settings.'
                    : 'No active work session. Saved Skill settings apply when work starts.'}
                </p>
              </div>
              <TextInput
                label="Filter Skills"
                value={skillFilter()}
                onValue={setSkillFilter}
                placeholder="Name, lifecycle class, or declared source"
                hint={`${snapshot().skills.length} known Skill(s) on this Runner.`}
                disabled={capabilitiesBusy()}
              />
              <Show
                when={snapshot().skills.length > 0}
                fallback={<p class="rr-empty">No Skill is available on this Runner.</p>}
              >
                <ul class="rr-list" aria-label="Skills available on this Runner">
                  <For each={snapshot().skills.filter((skill) => {
                    const query = skillFilter().trim().toLowerCase();
                    if (!query) return true;
                    return [
                      skill.name,
                      skill.lifecycle_class,
                      provenanceSummary(skill),
                    ].some((value) => value.toLowerCase().includes(query));
                  })}>
                    {(skill) => {
                      const enabledForTarget = () => skill.lifecycle_class === 'system' || skill.projects.includes(targetProject());
                      const membershipAction = () => enabledForTarget() ? 'disable' as const : 'enable' as const;
                      const membershipReason = () => blockedReason(skill, membershipAction());
                      const defaultReason = () => blockedReason(skill, 'set-default');
                      const updateReason = () => blockedReason(skill, 'update');
                      const uninstallReason = () => blockedReason(skill, 'uninstall');
                      return (
                        <li class="rr-item">
                          <div class="rr-item__main">
                            <span class="rr-item__name rr-machine">{skill.name}</span>
                            <span class="rr-item__detail" dir="auto">{provenanceSummary(skill)}</span>
                            <Show when={packageHash(skill)}>
                              {(hash) => <span class="rr-item__detail">Package identity SHA-256: <bdi class="rr-machine-inline" dir="ltr">{hash()}</bdi></span>}
                            </Show>
                            <Show when={skill.remediation}>
                              {(message) => <span class="rr-item__detail" role="alert" dir="auto">{message()}</span>}
                            </Show>
                            <For each={skill.blocked_actions ?? []}>
                              {(blocked) => (
                                <span class="rr-item__detail">
                                  {blocked.action} blocked: {blocked.reason}
                                </span>
                              )}
                            </For>
                          </div>
                          <div class="rr-item__actions">
                            <Badge>{lifecycleLabel(skill)}</Badge>
                            <Show
                              when={skill.lifecycle_class === 'system' || skill.projects.length > 0}
                              fallback={<Badge>No repository scope</Badge>}
                            >
                              <Show
                                when={skill.lifecycle_class === 'system' || (snapshot().projects.length > 0 && skill.projects.length === snapshot().projects.length)}
                                fallback={<For each={skill.projects}>{project => <Badge tone="warn">{project}</Badge>}</For>}
                              >
                                <Badge tone="ok">Global</Badge>
                              </Show>
                            </Show>
                            <Badge tone={skill.active_in_current_lease === true ? 'ok' : 'neutral'}>
                              {skill.active_in_current_lease === null
                                ? 'No active work'
                                : skill.active_in_current_lease
                                  ? 'Available to active work'
                                  : 'Available to new work'}
                            </Badge>
                            <Badge>
                              {skill.lifecycle_class === 'system'
                                ? 'Future default: not applicable'
                                : skill.default_for_new_projects
                                  ? 'Future default: enabled'
                                  : 'Future default: disabled'}
                            </Badge>
                            <Badge tone={skill.dependency_complete ? 'ok' : 'warn'}>
                              {skill.dependency_complete ? 'Dependencies: complete' : 'Dependencies: blocked'}
                            </Badge>

                            <Show when={skill.lifecycle_class !== 'system'}>
                              <Button
                                disabled={capabilitiesBusy() || !targetProject() || !actionAllowed(skill, membershipAction())}
                                title={membershipReason() || undefined}
                                onClick={() => void props.store.changeCapability({
                                  action: membershipAction(),
                                  name: skill.name,
                                }, targetProject())}
                              >
                                {enabledForTarget() ? 'Disable for repository' : 'Enable for repository'}
                              </Button>
                              <Button
                                disabled={capabilitiesBusy() || !actionAllowed(skill, 'set-default')}
                                title={defaultReason() || undefined}
                                onClick={() => void props.store.changeCapability({
                                  action: 'set-default',
                                  name: skill.name,
                                  enabled: !skill.default_for_new_projects,
                                }, targetProject())}
                              >
                                {skill.default_for_new_projects ? 'Remove future default' : 'Make future default'}
                              </Button>
                            </Show>

                            <Show when={skill.lifecycle_class === 'imported'}>
                              <Button
                                disabled={capabilitiesBusy() || !actionAllowed(skill, 'update')}
                                title={updateReason() || undefined}
                                onClick={() => beginUpdate(skill)}
                              >
                                Update package
                              </Button>
                              <Button
                                variant="danger"
                                disabled={capabilitiesBusy() || !actionAllowed(skill, 'uninstall')}
                                title={uninstallReason() || undefined}
                                onClick={() => beginUninstall(skill)}
                              >
                                Uninstall from Runner
                              </Button>
                            </Show>

                            <Show when={skill.lifecycle_class === 'core' || skill.lifecycle_class === 'unmanaged'}>
                              <Badge>
                                {skill.lifecycle_class === 'core' ? 'Release protected' : 'Developer does not own package'}
                              </Badge>
                            </Show>
                          </div>
                        </li>
                      );
                    }}
                  </For>
                </ul>
              </Show>
            </>
          )}
        </Show>
      </Panel>

      <Panel
        title={packageMode() === 'update' ? 'Update Skill package' : 'Install Skill package'}
        hint={
          packageMode() === 'update'
            ? 'Update an existing Developer-managed alias from a Runner-local package directory. The declared source URL must remain the same; version/commit and package identity may change.'
            : 'Install an intact package from a directory on the selected Runner. Developer records the declared credential-free source URL, version/commit, and immutable package identity.'
        }
      >
        <div class="rr-row">
          <TextInput
            label="Skill alias"
            value={name()}
            onValue={setName}
            placeholder="my-skill"
            direction="ltr"
            hint={packageMode() === 'update' ? 'Alias is fixed while updating.' : 'New Developer-managed alias.'}
            disabled={capabilitiesBusy() || packageMode() === 'update'}
          />
          <TextInput
            label="Advanced: Runner-local package directory"
            value={sourcePath()}
            onValue={setSourcePath}
            placeholder="/path/on/runner/to/skill"
            direction="ltr"
            hint="This path is resolved on the selected Runner, not on the browser device."
            disabled={capabilitiesBusy()}
          />
        </div>
        <div class="rr-row">
          <TextInput
            label="Declared source URL"
            value={sourceUrl()}
            onValue={setSourceUrl}
            placeholder="https://github.com/owner/repository"
            direction="ltr"
            hint={
              packageMode() === 'update'
                ? 'Must match the source URL recorded for the installed alias.'
                : 'Credential-free canonical HTTPS source claim; Developer does not independently fetch or verify this URL.'
            }
            disabled={capabilitiesBusy() || packageMode() === 'update'}
          />
          <TextInput
            label="Declared version or commit"
            value={version()}
            onValue={setVersion}
            placeholder="v1.2.3 or commit SHA"
            direction="ltr"
            hint="Recorded as declared provenance; the package SHA-256 identifies the exact imported payload plus declared metadata."
            disabled={capabilitiesBusy()}
          />
        </div>
        <div class="rr-row">
          <Button
            variant="primary"
            disabled={capabilitiesBusy() || !packageReady()}
            onClick={() => void savePackage()}
          >
            {packageMode() === 'update' ? 'Update package' : 'Install package'}
          </Button>
          <Show when={packageMode() === 'update'}>
            <Button disabled={capabilitiesBusy()} onClick={resetPackageForm}>
              Cancel update
            </Button>
          </Show>
          <span class="rr-field__hint">
            Installing a package does not automatically enable it for a repository or interrupt active work.
          </span>
        </div>
      </Panel>

      <Show when={uninstallSkill()}>
        {(skill) => (
          <Dialog title={`Uninstall ${skill().name} from this Runner?`} onClose={cancelUninstall}>
            <div class="rr-stack">
              <p>
                This is Runner-global. It removes the active alias from this Runner and removes that alias from every project and future-project default membership. Immutable package history and already-open leases remain unchanged.
              </p>
              <p>
                Type <strong><bdi class="rr-machine-inline" dir="ltr">{skill().name}</bdi></strong> to confirm.
              </p>
              <TextInput
                label="Confirm Skill name"
                value={uninstallConfirmation()}
                onValue={setUninstallConfirmation}
                placeholder={skill().name}
                direction="ltr"
                disabled={capabilitiesBusy()}
              />
              <div class="rr-row">
                <Button
                  variant="danger"
                  disabled={capabilitiesBusy() || uninstallConfirmation() !== skill().name}
                  onClick={() => void confirmUninstall()}
                >
                  Uninstall from Runner
                </Button>
                <Button disabled={capabilitiesBusy()} onClick={cancelUninstall}>
                  Cancel
                </Button>
              </div>
            </div>
          </Dialog>
        )}
      </Show>
    </div>
  );
}
