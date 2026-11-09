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
type SkillAction = Skill['allowed_actions'][number];

function actionAllowed(skill: Skill, action: SkillAction): boolean {
  return skill.allowed_actions.includes(action);
}

function blockedReason(skill: Skill, action: SkillAction): string {
  return skill.blocked_actions?.find(blocked => blocked.action === action)?.reason ?? '';
}

function provenanceSummary(skill: Skill): string {
  const provenance = skill.provenance;
  if (provenance.kind === 'declared') {
    const source = provenance.source_url ? `Source: ${provenance.source_url}` : 'Declared source unavailable';
    const version = provenance.version ? `Version: ${provenance.version}` : '';
    return [source, version].filter(Boolean).join(' · ');
  }
  return provenance.kind === 'release' ? 'Release-provided Skill' : 'Existing unmanaged Skill';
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
  const [targetProject, setTargetProject] = createSignal(
    state.projects?.find(project => project.visible)?.name ?? state.projects?.[0]?.name ?? '',
  );
  const [skillFilter, setSkillFilter] = createSignal('');
  const [packageMode, setPackageMode] = createSignal<'install' | 'update' | null>(null);
  const [name, setName] = createSignal('');
  const [sourcePath, setSourcePath] = createSignal('');
  const [sourceUrl, setSourceUrl] = createSignal('');
  const [version, setVersion] = createSignal('');
  const [removeName, setRemoveName] = createSignal<string | null>(null);
  const [removeConfirmation, setRemoveConfirmation] = createSignal('');

  const busy = () =>
    state.capabilitiesConnection === 'loading' || state.capabilitiesConnection === 'mutating';

  const removeSkill = () =>
    state.capabilities?.skills.find(skill => skill.name === removeName()) ?? null;

  function resetPackageDialog(): void {
    setPackageMode(null);
    setName('');
    setSourcePath('');
    setSourceUrl('');
    setVersion('');
  }

  function beginInstall(): void {
    resetPackageDialog();
    setPackageMode('install');
  }

  function beginUpdate(skill: Skill): void {
    setPackageMode('update');
    setName(skill.name);
    setSourcePath('');
    setSourceUrl(skill.provenance.source_url ?? '');
    setVersion(skill.provenance.version ?? '');
  }

  async function savePackage(): Promise<void> {
    if (!packageMode() || !name().trim() || !sourcePath().trim() || !sourceUrl().trim() || !version().trim()) return;
    const common = {
      name: name().trim(),
      runner_source_path: sourcePath().trim(),
      source_url: sourceUrl().trim(),
      version: version().trim(),
    };
    const ok = packageMode() === 'update'
      ? await props.store.changeCapability({ action: 'update', ...common }, '')
      : await props.store.changeCapability({ action: 'install', ...common }, '');
    if (ok) resetPackageDialog();
  }

  async function changeSkill(skill: Skill, action: Extract<SkillAction, 'enable' | 'disable' | 'reinstall'>): Promise<void> {
    await props.store.changeCapability({ action, name: skill.name }, '');
  }

  function beginRemove(skill: Skill): void {
    setRemoveName(skill.name);
    setRemoveConfirmation('');
  }

  function cancelRemove(): void {
    setRemoveName(null);
    setRemoveConfirmation('');
  }

  async function confirmRemove(): Promise<void> {
    const skill = removeSkill();
    if (!skill || removeConfirmation() !== skill.name) return;
    if (await props.store.changeCapability({ action: 'remove', name: skill.name }, '')) cancelRemove();
  }

  return (
    <div class="rr-stack">
      <Panel
        title="Capability scope"
        hint="MCP servers and Skills are Runner-global. A repository is selected only when a live MCP test needs repository execution context."
      >
        <label class="rr-field">
          <span class="rr-field__label">Repository for MCP tests</span>
          <select
            class="rr-select"
            value={targetProject()}
            disabled={busy() || !state.projects?.length}
            onChange={event => setTargetProject(event.currentTarget.value)}
          >
            <Show when={!state.projects?.length}>
              <option value="">Add a repository to run provider tests</option>
            </Show>
            <For each={state.projects ?? []}>
              {project => <option value={project.name}>{project.name}{project.visible ? '' : ' · hidden from model'}</option>}
            </For>
          </select>
          <span class="rr-field__hint">Changing this selection never enables or disables an MCP or Skill.</span>
        </label>
      </Panel>

      <McpServersPanel store={props.store} targetProject={targetProject} />

      <Panel
        title="Skills"
        hint="Skills are installed and enabled once for this Runner. New leases capture the current global set; existing work keeps its immutable snapshot."
        actions={<Button disabled={busy()} onClick={beginInstall}>Add Skill</Button>}
      >
        <Show when={state.capabilitiesError}>
          {error => <p class="rr-empty" role="alert">{error()}</p>}
        </Show>
        <Show when={state.capabilities}>
          {snapshot => (
            <div class="rr-stack">
              <div class={snapshot().lease_active ? 'rr-banner rr-banner--warn' : 'rr-banner rr-banner--notice'}>
                <p class="rr-banner__text">
                  {snapshot().lease_active
                    ? 'Active work keeps its captured Skills. Runner-global changes apply to newly opened work.'
                    : 'No active work is holding an older Skill snapshot.'}
                </p>
              </div>

              <TextInput
                label="Filter Skills"
                value={skillFilter()}
                onValue={setSkillFilter}
                placeholder="Name, lifecycle, or source"
                hint={`${snapshot().skills.length} known Skill(s) on this Runner.`}
                disabled={busy()}
              />

              <Show when={snapshot().skills.length > 0} fallback={<p class="rr-empty">No Skill is installed on this Runner.</p>}>
                <ul class="rr-list" aria-label="Runner-global Skills">
                  <For each={snapshot().skills.filter(skill => {
                    const query = skillFilter().trim().toLowerCase();
                    return !query || [skill.name, skill.lifecycle_class, provenanceSummary(skill)]
                      .some(value => value.toLowerCase().includes(query));
                  })}>
                    {skill => (
                      <li class="rr-item">
                        <div class="rr-item__main">
                          <span class="rr-item__name rr-machine">{skill.name}</span>
                          <span class="rr-item__detail">{provenanceSummary(skill)}</span>
                          <Show when={skill.provenance.package_sha256}>
                            {hash => (
                              <span class="rr-item__detail">
                                Package SHA-256: <bdi class="rr-machine-inline" dir="ltr">{hash()}</bdi>
                              </span>
                            )}
                          </Show>
                          <Show when={skill.remediation}>
                            {message => <span class="rr-item__detail" role="alert">{message()}</span>}
                          </Show>
                          <For each={skill.blocked_actions ?? []}>
                            {blocked => <span class="rr-item__detail">{blocked.action} blocked: {blocked.reason}</span>}
                          </For>
                        </div>
                        <div class="rr-item__actions">
                          <Badge>{lifecycleLabel(skill)}</Badge>
                          <Badge tone={skill.installed && !skill.removed ? 'ok' : 'warn'}>
                            {skill.removed ? 'Removed' : skill.installed ? 'Installed' : 'Unavailable'}
                          </Badge>
                          <Badge tone={skill.enabled ? 'ok' : 'neutral'}>{skill.enabled ? 'Enabled' : 'Disabled'}</Badge>
                          <Badge tone={skill.dependency_complete ? 'ok' : 'warn'}>
                            {skill.dependency_complete ? 'Dependencies ready' : 'Dependencies blocked'}
                          </Badge>
                          <Badge tone={skill.active_in_current_lease === true ? 'ok' : 'neutral'}>
                            {skill.active_in_current_lease === true
                              ? 'Captured by active work'
                              : skill.active_in_current_lease === false
                                ? 'New work state'
                                : 'No active work'}
                          </Badge>

                          <Show when={skill.enabled && actionAllowed(skill, 'disable')}>
                            <Button
                              disabled={busy()}
                              title={blockedReason(skill, 'disable') || undefined}
                              onClick={() => void changeSkill(skill, 'disable')}
                            >
                              Disable
                            </Button>
                          </Show>
                          <Show when={!skill.enabled && !skill.removed && actionAllowed(skill, 'enable')}>
                            <Button
                              disabled={busy()}
                              title={blockedReason(skill, 'enable') || undefined}
                              onClick={() => void changeSkill(skill, 'enable')}
                            >
                              Enable
                            </Button>
                          </Show>
                          <Show when={actionAllowed(skill, 'reinstall')}>
                            <Button
                              disabled={busy()}
                              title={blockedReason(skill, 'reinstall') || undefined}
                              onClick={() => void changeSkill(skill, 'reinstall')}
                            >
                              {skill.removed ? 'Reinstall' : 'Repair / reinstall'}
                            </Button>
                          </Show>
                          <Show when={skill.lifecycle_class === 'imported' && actionAllowed(skill, 'update') && !skill.removed}>
                            <Button
                              disabled={busy()}
                              title={blockedReason(skill, 'update') || undefined}
                              onClick={() => beginUpdate(skill)}
                            >
                              Update
                            </Button>
                          </Show>
                          <Show when={actionAllowed(skill, 'remove') && !skill.removed}>
                            <Button
                              variant="danger"
                              disabled={busy()}
                              title={blockedReason(skill, 'remove') || undefined}
                              onClick={() => beginRemove(skill)}
                            >
                              Remove
                            </Button>
                          </Show>
                        </div>
                      </li>
                    )}
                  </For>
                </ul>
              </Show>
            </div>
          )}
        </Show>
      </Panel>

      <Show when={packageMode()}>
        {mode => (
          <Dialog title={mode() === 'update' ? `Update ${name()}` : 'Add Skill'} onClose={resetPackageDialog}>
            <div class="rr-stack">
              <TextInput
                label="Skill alias"
                value={name()}
                onValue={setName}
                direction="ltr"
                placeholder="my-skill"
                disabled={busy() || mode() === 'update'}
              />
              <TextInput
                label="Runner-local package directory"
                value={sourcePath()}
                onValue={setSourcePath}
                direction="ltr"
                placeholder="D:\path\to\skill"
                hint="The directory must contain the complete Skill package on this Runner."
                disabled={busy()}
              />
              <TextInput
                label="Declared source URL"
                value={sourceUrl()}
                onValue={setSourceUrl}
                direction="ltr"
                placeholder="https://github.com/owner/repository"
                disabled={busy() || mode() === 'update'}
              />
              <TextInput
                label="Version or commit"
                value={version()}
                onValue={setVersion}
                direction="ltr"
                placeholder="v1.2.3 or commit SHA"
                disabled={busy()}
              />
              <div class="rr-item__actions">
                <Button disabled={busy()} onClick={resetPackageDialog}>Cancel</Button>
                <Button
                  variant="primary"
                  disabled={busy() || !name().trim() || !sourcePath().trim() || !sourceUrl().trim() || !version().trim()}
                  onClick={() => void savePackage()}
                >
                  {mode() === 'update' ? 'Update Skill' : 'Install Skill'}
                </Button>
              </div>
            </div>
          </Dialog>
        )}
      </Show>

      <Show when={removeSkill()}>
        {skill => (
          <Dialog title={`Remove ${skill().name} from this Runner?`} onClose={cancelRemove}>
            <div class="rr-stack">
              <p>
                The Skill will disappear from new Runner leases. Existing work keeps its immutable snapshot.
                Reinstall remains available from the Runner registry/package history.
              </p>
              <p>
                Type <strong><bdi class="rr-machine-inline" dir="ltr">{skill().name}</bdi></strong> to confirm.
              </p>
              <TextInput
                label="Confirm Skill name"
                value={removeConfirmation()}
                onValue={setRemoveConfirmation}
                direction="ltr"
                placeholder={skill().name}
                disabled={busy()}
              />
              <div class="rr-item__actions">
                <Button disabled={busy()} onClick={cancelRemove}>Cancel</Button>
                <Button
                  variant="danger"
                  disabled={busy() || removeConfirmation() !== skill().name}
                  onClick={() => void confirmRemove()}
                >
                  Remove Skill
                </Button>
              </div>
            </div>
          </Dialog>
        )}
      </Show>
    </div>
  );
}
