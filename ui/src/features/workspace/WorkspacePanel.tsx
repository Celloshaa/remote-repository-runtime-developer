import { For, Show, createEffect, createMemo, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import { TextInput } from '../../design/primitives/TextInput';
import { desktopAvailable, pickRepositoryFolder, pickRepositoryRoot } from '../../app/desktop';
import type { AppStore } from '../../app/store';
import {
  cloneRemoteRepository,
  fetchRegisteredRepository,
  initializeRepository,
  inspectRepository,
  listRemoteRepositories,
  pullRegisteredRepository,
  writeRepositoryRoot,
} from '../../api/projects';
import type {
  ManageProjectsOutputRemoteRepositoryListRepositoriesItem,
  ManageProjectsOutputRepositoryInspection,
} from '../../types/contract';

export function WorkspacePanel(props: {
  store: AppStore;
  mode?: 'all' | 'storage' | 'github';
}): JSX.Element {
  const state = props.store.state;
  let githubSection: HTMLElement | undefined;
  let localSection: HTMLElement | undefined;
  const [path, setPath] = createSignal('');
  const [handoffTarget, setHandoffTarget] = createSignal('');
  const [localInspection, setLocalInspection] =
    createSignal<ManageProjectsOutputRepositoryInspection | null>(null);
  const [pickedContext, setPickedContext] = createSignal<string | null>(null);
  const [pickerError, setPickerError] = createSignal<string | null>(null);
  const [nonGitCandidate, setNonGitCandidate] = createSignal<string | null>(null);
  const [repositoryRootDraft, setRepositoryRootDraft] = createSignal('');
  const [catalogFilter, setCatalogFilter] = createSignal('');
  const [catalogPage, setCatalogPage] = createSignal(1);
  const [remoteRepositories, setRemoteRepositories] =
    createSignal<ManageProjectsOutputRemoteRepositoryListRepositoriesItem[]>([]);
  const [catalogHasMore, setCatalogHasMore] = createSignal(false);
  const [catalogLoaded, setCatalogLoaded] = createSignal(false);
  const [selectedRemote, setSelectedRemote] = createSignal<string[]>([]);
  const [repositoryBusy, setRepositoryBusy] = createSignal(false);
  const [repositoryError, setRepositoryError] = createSignal<string | null>(null);
  const [repositoryNotice, setRepositoryNotice] = createSignal<string | null>(null);
  const activePath = createMemo(
    () => state.repository?.repository ?? state.activeRepository ?? null,
  );

  createEffect(() => {
    setRepositoryRootDraft(state.repositoryRoot ?? '');
  });

  const runner = (): string | null => state.selectedRunner;

  const browseRepositoryRoot = async (): Promise<void> => {
    setRepositoryError(null);
    try {
      const selection = await pickRepositoryRoot();
      if (selection) setRepositoryRootDraft(selection.path);
    } catch (cause) {
      setRepositoryError(cause instanceof Error ? cause.message : 'Repository root picker unavailable.');
    }
  };

  const saveRepositoryRoot = async (): Promise<void> => {
    const selectedRunner = runner();
    const root = repositoryRootDraft().trim();
    if (!selectedRunner || !root || repositoryBusy()) return;
    setRepositoryBusy(true);
    setRepositoryError(null);
    setRepositoryNotice(null);
    try {
      const saved = await writeRepositoryRoot(selectedRunner, root);
      setRepositoryRootDraft(saved);
      await Promise.all([props.store.listProjects(), props.store.loadOnboarding()]);
      setRepositoryNotice('Canonical host repository root updated. Existing repositories were not moved.');
    } catch (cause) {
      setRepositoryError(cause instanceof Error ? cause.message : 'Repository root change failed.');
    } finally {
      setRepositoryBusy(false);
    }
  };

  const requestCatalog = async (selectedRunner: string, page: number): Promise<void> => {
    const result = await listRemoteRepositories(selectedRunner, page, 50, catalogFilter());
    setRemoteRepositories(result.repositories);
    setCatalogPage(result.page);
    setCatalogHasMore(result.has_more);
    setSelectedRemote([]);
    setCatalogLoaded(true);
  };

  const loadCatalog = async (page = catalogPage()): Promise<void> => {
    const selectedRunner = runner();
    if (!selectedRunner || repositoryBusy()) return;
    setRepositoryBusy(true);
    setRepositoryError(null);
    setRepositoryNotice(null);
    try {
      await requestCatalog(selectedRunner, page);
    } catch (cause) {
      setRepositoryError(cause instanceof Error ? cause.message : 'GitHub repository catalog unavailable.');
    } finally {
      setRepositoryBusy(false);
    }
  };

  let catalogAutoLoadedRunner: string | null = null;
  createEffect(() => {
    const selectedRunner = runner();
    const configured = state.githubCredentialConfigured;
    const busy = repositoryBusy();
    const catalogKey = `${selectedRunner}:${state.credentialsVersion}`;
    if (
      props.mode !== 'storage'
      && selectedRunner
      && configured
      && !busy
      && catalogAutoLoadedRunner !== catalogKey
    ) {
      catalogAutoLoadedRunner = catalogKey;
      void loadCatalog(1);
    }
  });

  const toggleRemote = (fullName: string, checked: boolean): void => {
    setSelectedRemote((current) => (
      checked
        ? Array.from(new Set([...current, fullName]))
        : current.filter((value) => value !== fullName)
    ));
  };

  const cloneSelectedRepositories = async (): Promise<void> => {
    const selectedRunner = runner();
    const selected = selectedRemote();
    if (!selectedRunner || selected.length === 0 || repositoryBusy()) return;
    setRepositoryBusy(true);
    setRepositoryError(null);
    setRepositoryNotice(null);
    try {
      const results: Awaited<ReturnType<typeof cloneRemoteRepository>>[] = [];
      for (const repository of selected) {
        results.push(await cloneRemoteRepository(selectedRunner, repository));
      }
      setSelectedRemote([]);
      await props.store.listProjects();
      const reused = results.filter(result => result.reused).length;
      setRepositoryNotice(
        selected.length === 1
          ? results[0]?.reused
            ? `Reused, synchronized, and registered ${selected[0]}. Use Open to start or continue work.`
            : `Cloned and registered ${selected[0]}. Use Open to start or continue work.`
          : reused > 0
            ? `Ready: ${selected.length} repositories registered; ${reused} existing clone(s) were reused and synchronized.`
            : `Cloned and registered ${selected.length} repositories. Use Open to start or continue work.`,
      );
    } catch (cause) {
      await props.store.listProjects();
      setRepositoryError(cause instanceof Error ? cause.message : 'Repository clone failed.');
    } finally {
      setRepositoryBusy(false);
    }
  };

  const syncRegisteredRepository = async (project: string, operation: 'fetch' | 'pull'): Promise<void> => {
    const selectedRunner = runner();
    if (!selectedRunner || repositoryBusy()) return;
    setRepositoryBusy(true);
    setRepositoryError(null);
    setRepositoryNotice(null);
    try {
      if (operation === 'fetch') {
        await fetchRegisteredRepository(selectedRunner, project);
      } else {
        await pullRegisteredRepository(selectedRunner, project);
      }
      setRepositoryNotice(`${operation === 'fetch' ? 'Fetched' : 'Pulled'} ${project} using its existing canonical clone.`);
    } catch (cause) {
      setRepositoryError(cause instanceof Error ? cause.message : `Repository ${operation} failed.`);
    } finally {
      setRepositoryBusy(false);
    }
  };

  const inspectExistingRepository = async (
    candidate: string,
  ): Promise<ManageProjectsOutputRepositoryInspection | null> => {
    const selectedRunner = runner();
    const repository = candidate.trim();
    if (!selectedRunner || !repository || repositoryBusy()) return null;
    setRepositoryBusy(true);
    setPickerError(null);
    setLocalInspection(null);
    setNonGitCandidate(null);
    try {
      const inspection = await inspectRepository(selectedRunner, repository);
      setPath(inspection.repository);
      setLocalInspection(inspection);
      return inspection;
    } catch (cause) {
      const message = cause instanceof Error ? cause.message : 'Selected folder is not a Git repository.';
      setPickerError(message);
      if (/not (?:inside a )?Git worktree|not a Git repository/i.test(message)) {
        setNonGitCandidate(repository);
      }
      return null;
    } finally {
      setRepositoryBusy(false);
    }
  };

  const registerExistingRepository = async (): Promise<void> => {
    const inspection = localInspection();
    if (!inspection || state.busy || repositoryBusy()) return;
    setPickerError(null);
    if (await props.store.createProject(inspection.suggested_project, [inspection.repository])) {
      setPath('');
      setLocalInspection(null);
      setNonGitCandidate(null);
      setPickedContext(null);
    }
  };

  const initializeAndRegisterRepository = async (): Promise<void> => {
    const selectedRunner = runner();
    const repository = nonGitCandidate()?.trim();
    if (!selectedRunner || !repository || state.busy || repositoryBusy()) return;
    setRepositoryBusy(true);
    setPickerError(null);
    try {
      const inspection = await initializeRepository(selectedRunner, repository);
      setPath(inspection.repository);
      setLocalInspection(inspection);
      setNonGitCandidate(null);
      if (await props.store.createProject(inspection.suggested_project, [inspection.repository])) {
        setPath('');
        setLocalInspection(null);
        setPickedContext(null);
        setRepositoryNotice('Initialized Git and registered ' + inspection.suggested_project + '.');
      } else {
        setPickerError('Git was initialized, but registration did not complete. Review the repository and try Register repository.');
      }
    } catch (cause) {
      setPickerError(cause instanceof Error ? cause.message : 'Git initialization failed.');
    } finally {
      setRepositoryBusy(false);
    }
  };

  const browseFolder = async (): Promise<void> => {
    setPickerError(null);
    setLocalInspection(null);
    setNonGitCandidate(null);
    try {
      const selection = await pickRepositoryFolder();
      if (!selection) return;
      setPath(selection.path);
      setPickedContext(
        selection.namespace === 'wsl' && selection.distribution
          ? `WSL 2 · ${selection.distribution}`
          : 'Windows',
      );
      await inspectExistingRepository(selection.path);
    } catch (cause) {
      setPickerError(cause instanceof Error ? cause.message : 'Folder picker unavailable.');
    }
  };

  return (
    <Panel
      title={props.mode === 'github' ? 'GitHub repositories' : 'Workspace'}
      hint={
        props.mode === 'storage'
          ? 'Choose the canonical Windows repository root used by both PowerShell and WSL execution.'
          : props.mode === 'github'
            ? 'Validate GitHub access, inspect metadata first, then explicitly choose any initial repositories to clone.'
            : 'Repositories registered on the selected Runner. The current lease is bound to that Runner.'
      }
      actions={
        <>
        <Show when={props.mode === undefined || props.mode === 'all'}>
          <Button
            variant="primary"
            disabled={state.busy || repositoryBusy()}
            onClick={() => {
              if (desktopAvailable()) void browseFolder();
              else {
                localSection?.scrollIntoView({ block: 'start' });
                localSection?.focus();
              }
            }}
          >
            Browse local repository…
          </Button>
          <Button
            disabled={state.busy || repositoryBusy()}
            onClick={() => {
              githubSection?.scrollIntoView({ block: 'start' });
              githubSection?.focus();
            }}
          >
            Clone from GitHub
          </Button>
        </Show>
        <Button disabled={state.busy} onClick={() => void props.store.listProjects()}>
          Refresh
        </Button>
        </>
      }
    >
      <Show when={props.mode !== 'github'}>
      <section class="rr-stack" aria-label="Canonical repository storage">
        <h3 class="rr-panel__title">Repository storage</h3>
        <p class="rr-item__detail">
          Developer keeps canonical repositories on the host path you choose and never creates a hidden mirror.
          {state.executionEnvironment?.platform === 'windows'
            ? <> WSL execution translates the same Windows files to <code>/mnt/&lt;drive&gt;/...</code>; cross-filesystem I/O can be slower, but switching targets never moves the repository.</>
            : <> Native execution uses the same host path directly.</>}
        </p>
        <div class="rr-row rr-workspace-add">
          <div class="rr-workspace-folder">
            <TextInput
              label="Canonical host repository root"
              value={repositoryRootDraft()}
              onValue={setRepositoryRootDraft}
              placeholder={state.executionEnvironment?.platform === 'linux' ? '/home/user/DeveloperRepositories' : 'D:\\DeveloperRepositories'}
              direction="ltr"
              disabled={repositoryBusy()}
            />
            <Show when={desktopAvailable()}>
              <Button
                disabled={repositoryBusy()}
                onClick={() => void browseRepositoryRoot()}
              >
                Browse…
              </Button>
            </Show>
          </div>
          <Button
            variant="primary"
            disabled={
              repositoryBusy()
              || repositoryRootDraft().trim() === ''
              || repositoryRootDraft().trim() === (state.repositoryRoot ?? '')
            }
            onClick={() => void saveRepositoryRoot()}
          >
            Save root
          </Button>
        </div>
        <Show when={state.repositoryRoot}>
          {(root) => (
            <p class="rr-item__detail">
              Current canonical root: <bdi class="rr-machine-inline" dir="ltr">{root()}</bdi>
            </p>
          )}
        </Show>
      </section>
      </Show>

      <Show when={props.mode !== 'storage'}>
      <section class="rr-stack" aria-label="GitHub repositories" tabIndex={-1} ref={githubSection} style={{ 'scroll-margin-block-start': 'var(--rr-topbar-height)' }}>
        <h3 class="rr-panel__title">GitHub repositories</h3>
        <p class="rr-item__detail">
          The token is validated against GitHub and stored only in the selected Runner's secure credential
          vault. Repository listing reads metadata only; cloning happens only after an explicit Clone selected
          action.
        </p>
        <div class="rr-row rr-workspace-add">
          <Button onClick={() => props.store.openCredentials()}>Manage owner credentials</Button>
          <Show when={state.githubCredentialConfigured}>
            <Badge tone="ok">Credential configured</Badge>
          </Show>
        </div>

        <Show when={state.githubCredentialConfigured}>
          <div class="rr-row rr-workspace-add">
            <TextInput
              label="Search accessible repositories"
              value={catalogFilter()}
              onValue={setCatalogFilter}
              placeholder="owner/name"
              direction="ltr"
              disabled={repositoryBusy()}
            />
            <Button disabled={repositoryBusy()} onClick={() => void loadCatalog(1)}>
              Search
            </Button>
          </div>
          <Show
            when={remoteRepositories().length > 0}
            fallback={
              <p class="rr-empty" role="status">
                {repositoryBusy()
                  ? 'Loading accessible GitHub repositories…'
                  : catalogLoaded()
                    ? 'No accessible repositories match this search.'
                    : 'Repository metadata loads automatically after GitHub validation.'}
              </p>
            }
          >
            <div class="rr-stack">
              <For each={remoteRepositories()}>
                {(repository) => (
                  <label class="rr-item rr-row">
                    <input
                      type="checkbox"
                      checked={selectedRemote().includes(repository.full_name)}
                      disabled={repositoryBusy() || repository.archived}
                      onChange={(event) => toggleRemote(repository.full_name, event.currentTarget.checked)}
                    />
                    <div class="rr-item__main">
                      <span class="rr-item__name rr-machine">{repository.full_name}</span>
                      <span class="rr-item__detail">
                        {repository.private ? 'Private' : 'Public'}
                        {repository.archived ? ' · Archived' : ''}
                        {repository.default_branch ? ` · default ${repository.default_branch}` : ''}
                      </span>
                    </div>
                  </label>
                )}
              </For>
              <div class="rr-item__actions">
                <Button
                  variant="primary"
                  disabled={
                    repositoryBusy()
                    || selectedRemote().length === 0
                    || !state.repositoryRoot
                  }
                  onClick={() => void cloneSelectedRepositories()}
                >
                  Clone selected ({selectedRemote().length})
                </Button>
                <Button
                  disabled={repositoryBusy() || catalogPage() <= 1}
                  onClick={() => void loadCatalog(catalogPage() - 1)}
                >
                  Previous
                </Button>
                <Button
                  disabled={repositoryBusy() || !catalogHasMore()}
                  onClick={() => void loadCatalog(catalogPage() + 1)}
                >
                  Next
                </Button>
                <span class="rr-item__detail">Page {catalogPage()}</span>
              </div>
              <Show when={!state.repositoryRoot}>
                <p class="rr-empty" role="status">
                  Choose the canonical host repository root before cloning.
                </p>
              </Show>
            </div>
          </Show>
        </Show>

        <Show when={repositoryNotice()}>
          {(notice) => <p class="rr-item__detail" role="status">{notice()}</p>}
        </Show>
        <Show when={repositoryError()}>
          {(error) => <p class="rr-empty" role="alert">{error()}</p>}
        </Show>
      </section>
      </Show>

      <Show when={props.mode === undefined || props.mode === 'all'}>
      <Show when={state.handoff}>
        {(handoff) => <p role="status" class="rr-help">{handoff().state}: {handoff().reason}</p>}
      </Show>
      <Show
        when={activePath()}
        fallback={<p class="rr-empty">No workspace is active on this Runner.</p>}
      >
        {(repository) => (
          <section class="rr-stack" aria-label="Active workspace">
            <div class="rr-row">
              <div class="rr-item__main">
                <span class="rr-item__name rr-machine">{repository()}</span>
                <span class="rr-item__detail">
                  {state.repository
                    ? `Project: ${state.repository.project}`
                    : 'Observed from the Runner without creating another lease.'}
                </span>
              </div>
              <Badge tone="ok">Active</Badge>
              <Show when={state.repository}>
                <Button
                  variant="danger"
                  disabled={state.busy}
                  onClick={() => void props.store.closeRepository()}
                >
                  Close
                </Button>
              </Show>
            </div>
            <Show when={state.repository && state.runners.length > 1}>
              <div class="rr-row">
                <label for="rr-workspace-handoff">Switch workspace machine</label>
                <select id="rr-workspace-handoff" class="rr-nav__select" value={handoffTarget()}
                  disabled={state.busy} onChange={event => setHandoffTarget(event.currentTarget.value)}>
                  <option value="">Choose target machine</option>
                  <For each={state.runners.filter(runner => runner.slug !== state.selectedRunner)}>
                    {runner => <option value={runner.slug}>{runner.slug}</option>}
                  </For>
                </select>
                <Button disabled={state.busy || !handoffTarget()}
                  onClick={() => void props.store.switchWorkspaceMachine(handoffTarget())}>Switch machine</Button>
              </div>
              <p class="rr-help">Checks Git state, closes this work session, synchronizes the target clone safely, then opens a new session. Local changes and unpublished commits block automatic handoff.</p>
              <Show when={state.handoff?.state === 'source-unverified'}>
                <Button disabled={state.busy || !handoffTarget()}
                  onClick={() => void props.store.switchWorkspaceMachine(handoffTarget(), true)}>
                  Continue from GitHub latest with source unverified
                </Button>
              </Show>
            </Show>
          </section>
        )}
      </Show>

      <h3 class="rr-panel__title">Registered workspaces</h3>
      <Show
        when={state.projects}
        fallback={<p class="rr-empty">Loading registered workspaces…</p>}
      >
        {(projects) => (
          <Show
            when={projects().length > 0}
            fallback={<p class="rr-empty">No workspace is registered on this Runner.</p>}
          >
            <div class="rr-stack">
              <For each={projects()}>
                {(project) => (
                  <section class="rr-item">
                    <div class="rr-item__main">
                      <For each={project.working_dirs}>
                        {(dir) => (
                          <div class="rr-row">
                            <div class="rr-item__main">
                              <span class="rr-item__name rr-machine">{dir}</span>
                              <span class="rr-item__detail">Project: <bdi class="rr-machine-inline" dir="ltr">{project.name}</bdi></span>
                            </div>
                            <Show
                              when={state.repository?.repository === dir}
                              fallback={
                                <Button
                                  disabled={state.busy}
                                  onClick={() => void props.store.openRepository(dir)}
                                >
                                  Open
                                </Button>
                              }
                            >
                              <Badge tone="ok">Active</Badge>
                            </Show>
                          </div>
                        )}
                      </For>
                    </div>
                    <div class="rr-item__actions">
                      <Button
                        disabled={state.busy || repositoryBusy()}
                        onClick={() => void syncRegisteredRepository(project.name, 'fetch')}
                      >
                        Fetch
                      </Button>
                      <Button
                        disabled={
                          state.busy
                          || repositoryBusy()
                          || project.working_dirs.some((dir) => dir === activePath())
                        }
                        onClick={() => void syncRegisteredRepository(project.name, 'pull')}
                      >
                        Pull
                      </Button>
                      <Button
                        variant="danger"
                        disabled={
                          state.busy ||
                          project.working_dirs.some((dir) => dir === activePath())
                        }
                        onClick={() => void props.store.deleteProject(project.name)}
                      >
                        Remove registration
                      </Button>
                    </div>
                  </section>
                )}
              </For>
            </div>
          </Show>
        )}
      </Show>

      <section class="rr-stack" aria-label="Add an existing Git repository" tabIndex={-1} ref={localSection} style={{ 'scroll-margin-block-start': 'var(--rr-topbar-height)' }}>
        <h3 class="rr-panel__title">Add an existing Git repository</h3>
        <div class="rr-stack">
          <p class="rr-item__detail">
            Choose an existing Git worktree. Developer derives the project name from the folder and
            refuses non-Git directories unless you explicitly choose Initialize Git; repository files are never copied or moved.
          </p>
          <Show
            when={desktopAvailable()}
            fallback={
              <div class="rr-stack">
                <TextInput
                  label="Exact Git repository path"
                  value={path()}
                  onValue={(value) => {
                    setPath(value);
                    setLocalInspection(null);
                    setNonGitCandidate(null);
                    setPickedContext(null);
                  }}
                  placeholder="/home/owner/code/video-studio"
                  direction="ltr"
                />
                <Button
                  disabled={state.busy || repositoryBusy() || path().trim() === ''}
                  onClick={() => void inspectExistingRepository(path())}
                >
                  Inspect Git repository
                </Button>
              </div>
            }
          >
            <Button disabled={state.busy || repositoryBusy()} onClick={() => void browseFolder()}>
              Browse for Git repository…
            </Button>
          </Show>
          <Show when={localInspection()}>
            {(inspection) => (
              <section class="rr-item" aria-label="Selected local Git repository">
                <div class="rr-item__main">
                  <span class="rr-item__name">{inspection().suggested_project}</span>
                  <span class="rr-item__detail rr-machine">{inspection().repository}</span>
                  <span class="rr-item__detail">
                    {inspection().branch ? `Branch: ${inspection().branch}` : 'Detached HEAD or no current branch'}
                    {inspection().origin ? ` · Origin: ${inspection().origin}` : ' · No origin configured'}
                  </span>
                </div>
                <Button
                  variant="primary"
                  disabled={state.busy || repositoryBusy()}
                  onClick={() => void registerExistingRepository()}
                >
                  Register repository
                </Button>
              </section>
            )}
          </Show>
          <Show when={nonGitCandidate()}>
            {(candidate) => (
              <section class="rr-item" aria-label="Initialize selected folder as Git repository">
                <div class="rr-item__main">
                  <span class="rr-item__name">Not a Git repository</span>
                  <span class="rr-item__detail rr-machine">{candidate()}</span>
                  <span class="rr-item__detail">
                    Initialize only if you want Developer to run <code>git init</code> in this exact folder. Existing files are preserved; Git is never initialized during Browse or Inspect.
                  </span>
                </div>
                <Button
                  variant="primary"
                  disabled={state.busy || repositoryBusy()}
                  onClick={() => void initializeAndRegisterRepository()}
                >
                  Initialize Git &amp; register
                </Button>
              </section>
            )}
          </Show>
          <Show when={pickedContext()}>
            {(context) => (
              <p class="rr-item__detail rr-desktop-context">
                Selected from <strong>{context()}</strong>. Developer resolves the chosen folder to its canonical Git worktree root before registration; the Runner performs any WSL path translation for the chosen runtime.
              </p>
            )}
          </Show>
          <Show when={pickerError()}>
            {(error) => <p class="rr-empty" role="alert">{error()}</p>}
          </Show>
          <Show when={!desktopAvailable()}>
            <p class="rr-item__detail">
              Online access accepts an exact path and inspects it before registration. Native folder pickers are host-owned; WSL path translation is exposed only when the Runner reports WSL capability.
            </p>
          </Show>
        </div>
      </section>
      </Show>
    </Panel>
  );
}
