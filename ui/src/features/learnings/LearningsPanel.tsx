import { For, Show, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import { Dialog } from '../../design/composites/Dialog';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import { TextArea } from '../../design/primitives/TextArea';
import { TextInput } from '../../design/primitives/TextInput';
import type { AppStore, DeveloperLearning } from '../../app/store';
import './learnings.css';

function parseTags(value: string): string[] {
  return value
    .split(',')
    .map(tag => tag.trim())
    .filter((tag, index, tags) => tag.length > 0 && tags.indexOf(tag) === index);
}

export function LearningsPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const [editingId, setEditingId] = createSignal<string | null>(null);
  const [content, setContent] = createSignal('');
  const [tags, setTags] = createSignal('');
  const [scope, setScope] = createSignal('global');
  const [deleteTarget, setDeleteTarget] = createSignal<DeveloperLearning | null>(null);
  let editor!: HTMLDivElement;
  let returnFocus: HTMLElement | null = null;

  const scopeLabel = (learning: DeveloperLearning): string =>
    learning.scope === 'global' ? 'Global' : learning.scope;

  const focusEditor = (): void => {
    queueMicrotask(() => editor?.querySelector<HTMLTextAreaElement>('textarea')?.focus());
  };

  const resetEditor = (restoreFocus = false): void => {
    setEditingId(null);
    setContent('');
    setTags('');
    setScope('global');
    if (restoreFocus) {
      const target = returnFocus;
      returnFocus = null;
      queueMicrotask(() => target?.focus());
    }
  };

  const createNew = (target: HTMLElement): void => {
    returnFocus = target;
    resetEditor(false);
    focusEditor();
  };

  const edit = (learning: DeveloperLearning, target: HTMLElement): void => {
    returnFocus = target;
    setEditingId(learning.id);
    setContent(learning.content);
    setTags(learning.tags.join(', '));
    setScope(learning.scope);
    focusEditor();
  };

  const save = async (): Promise<void> => {
    if (!content().trim()) return;
    const ok = await props.store.recordOrUpdateLearning({
      ...(editingId() ? { id: editingId()! } : {}),
      scope: scope(),
      content: content(),
      tags: parseTags(tags()),
    });
    if (ok) resetEditor(true);
  };

  const confirmDelete = async (): Promise<void> => {
    const target = deleteTarget();
    if (!target) return;
    if (await props.store.forgetLearning(target.id)) setDeleteTarget(null);
  };

  return (
    <div class="rr-stack">
      <Panel
        title="Learnings"
        hint="Reusable operational knowledge from the existing Runner Learning authority. Global records cross repository boundaries; project records are visible only in their owning project."
        actions={
          <div class="rr-item__actions">
            <Button
              disabled={state.busy || !state.selectedRunner}
              onClick={event => createNew(event.currentTarget)}
            >
              New Learning
            </Button>
            <Button
              disabled={state.busy || !state.selectedRunner}
              onClick={() => void props.store.loadLearnings()}
            >
              Refresh
            </Button>
          </div>
        }
      >
        <div class="learning-scope-explainer">
          <p><strong>Global scope</strong> applies across this Runner.</p>
          <p><strong>Repository scope</strong> applies only to the exact repository named on its colored scope chip.</p>
        </div>

          <div
            ref={editor}
            class="learning-editor rr-stack"
            aria-label={editingId() ? 'Edit Learning' : 'Create Learning'}
          >
            <div class="learning-editor__heading">
              <div>
                <h3 class="rr-panel__title">{editingId() ? 'Edit Learning' : 'Create Learning'}</h3>
                <Show when={editingId()}>
                  {id => <p class="rr-field__hint">Record ID is immutable while editing: <code>{id()}</code></p>}
                </Show>
              </div>
              <Show when={editingId()}>
                <Button disabled={state.busy} onClick={() => resetEditor(true)}>Cancel edit</Button>
              </Show>
            </div>

            <TextArea
              label="Learning content"
              value={content()}
              onValue={setContent}
              rows={5}
              placeholder="Record a verified reusable operational lesson."
              hint="Write the complete reusable fact or procedure. Mixed Persian/English prose follows its own bidi direction."
              disabled={state.busy}
            />

            <TextInput
              label="Tags"
              value={tags()}
              onValue={setTags}
              placeholder="runtime, recovery, git"
              hint="Comma-separated tags. Empty entries and exact duplicates are removed before saving."
              disabled={state.busy}
            />

            <label class="rr-field">
              <span class="rr-field__label">Scope</span>
              <select
                class="rr-select"
                aria-label="Learning scope"
                value={scope()}
                disabled={state.busy}
                onChange={event => setScope(event.currentTarget.value)}
              >
                <option value="global">Global · all repositories on this Runner</option>
                <For each={state.projects ?? []}>
                  {project => <option value={project.name}>Repository · {project.name}</option>}
                </For>
              </select>
              <span class="rr-field__hint">
                Scope is deliberate and may be changed during edit; the existing Learning ID remains unchanged.
              </span>
            </label>

            <Show when={scope() === 'global'}>
              <div class="rr-banner rr-banner--warn" role="note">
                <p class="rr-banner__text">
                  Global blast radius: this record is visible across this Runner's projects. Editing it changes the same global Learning everywhere; it does not create project copies.
                </p>
              </div>
            </Show>

            <div class="rr-item__actions">
              <Button
                variant="primary"
                disabled={state.busy || !content().trim()}
                onClick={() => void save()}
              >
                {editingId() ? 'Save Learning changes' : 'Create Learning'}
              </Button>
              <Show when={!editingId() && (content() || tags() || scope() !== 'global')}>
                <Button disabled={state.busy} onClick={() => resetEditor(false)}>Clear</Button>
              </Show>
            </div>
          </div>

          <Show
            when={state.learnings}
            fallback={
              <p class="rr-empty">
                {state.busy
                  ? 'Loading learnings…'
                  : state.error
                    ? 'Learning data is unavailable. Refresh to retry.'
                    : 'Learning data has not been loaded.'}
              </p>
            }
          >
            {snapshot => (
              <Show
                when={snapshot().learnings.length > 0}
                fallback={<p class="rr-empty">No operational learnings are available. Create a project or global Learning above.</p>}
              >
                <ul class="rr-list" aria-label="Visible Learnings">
                  <For each={snapshot().learnings}>
                    {item => (
                      <li class="rr-item learning-item">
                        <div class="rr-item__main learning-item__main">
                          <p class="learning-content" dir="auto">{item.content}</p>
                          <div class="learning-meta">
                            <Badge tone={item.scope === 'global' ? 'ok' : 'warn'}>{scopeLabel(item)}</Badge>
                            <span class="rr-item__detail">Updated {new Date(item.updated_at).toLocaleString()}</span>
                            <span class="rr-item__detail">ID: <bdi class="rr-machine-inline" dir="ltr">{item.id}</bdi></span>
                          </div>
                          <Show
                            when={item.tags.length > 0}
                            fallback={<span class="rr-item__detail">No tags</span>}
                          >
                            <div class="learning-tags" aria-label="Learning tags">
                              <For each={item.tags}>{tag => <Badge><bdi dir="auto">{tag}</bdi></Badge>}</For>
                            </div>
                          </Show>
                        </div>
                        <div class="rr-item__actions">
                          <Button
                            disabled={state.busy}
                            onClick={event => edit(item, event.currentTarget)}
                          >
                            Edit
                          </Button>
                          <Button
                            variant="danger"
                            disabled={state.busy}
                            onClick={() => setDeleteTarget(item)}
                          >
                            Delete
                          </Button>
                        </div>
                      </li>
                    )}
                  </For>
                </ul>
              </Show>
            )}
          </Show>
      </Panel>

      <Show when={deleteTarget()}>
        {target => (
          <Dialog title="Delete Learning permanently?" onClose={() => setDeleteTarget(null)}>
            <div class="rr-stack">
              <p>This permanently removes exactly this visible record from the Runner Learning store.</p>
              <div class="learning-delete-summary">
                <p class="learning-content" dir="auto">{target().content}</p>
                <p><strong>Scope:</strong> {scopeLabel(target())}</p>
                <p><strong>ID:</strong> <code>{target().id}</code></p>
              </div>
              <Show when={target().scope === 'global'}>
                <div class="rr-banner rr-banner--warn" role="alert">
                  <p class="rr-banner__text">
                    Global blast radius: deleting this record removes the same global Learning from every project on this Runner. This action is permanent.
                  </p>
                </div>
              </Show>
              <Show when={target().scope !== 'global'}>
                <p class="rr-field__hint">
                  This project-scoped record is visible only in <bdi class="rr-machine-inline" dir="ltr">{target().scope}</bdi>, but deletion is still permanent.
                </p>
              </Show>
              <div class="rr-item__actions">
                <Button
                  variant="danger"
                  disabled={state.busy}
                  onClick={() => void confirmDelete()}
                >
                  Delete permanently
                </Button>
                <Button disabled={state.busy} onClick={() => setDeleteTarget(null)}>Cancel</Button>
              </div>
            </div>
          </Dialog>
        )}
      </Show>
    </div>
  );
}
