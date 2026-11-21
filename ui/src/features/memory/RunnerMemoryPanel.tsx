import { For, Show, createSignal } from 'solid-js';
import type { JSX } from 'solid-js';
import { Dialog } from '../../design/composites/Dialog';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';
import { TextArea } from '../../design/primitives/TextArea';
import { TextInput } from '../../design/primitives/TextInput';
import type { AppStore, RunnerMemory } from '../../app/store';
import './memory.css';

function parseTags(value: string): string[] {
  return value
    .split(',')
    .map(tag => tag.trim())
    .filter((tag, index, tags) => tag.length > 0 && tags.indexOf(tag) === index);
}

export function RunnerMemoryPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const [editingId, setEditingId] = createSignal<string | null>(null);
  const [content, setContent] = createSignal('');
  const [tags, setTags] = createSignal('');
  const [deleteTarget, setDeleteTarget] = createSignal<RunnerMemory | null>(null);
  let editor!: HTMLDivElement;
  let returnFocus: HTMLElement | null = null;

  const focusEditor = (): void => {
    queueMicrotask(() => editor?.querySelector<HTMLTextAreaElement>('textarea')?.focus());
  };

  const resetEditor = (restoreFocus = false): void => {
    setEditingId(null);
    setContent('');
    setTags('');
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

  const edit = (memory: RunnerMemory, target: HTMLElement): void => {
    returnFocus = target;
    setEditingId(memory.id);
    setContent(memory.content);
    setTags(memory.tags.join(', '));
    focusEditor();
  };

  const save = async (): Promise<void> => {
    if (!content().trim()) return;
    const ok = await props.store.recordOrUpdateRunnerMemory({
      ...(editingId() ? { id: editingId()! } : {}),
      content: content(),
      tags: parseTags(tags()),
    });
    if (ok) resetEditor(true);
  };

  const confirmDelete = async (): Promise<void> => {
    const target = deleteTarget();
    if (!target) return;
    if (await props.store.forgetRunnerMemory(target.id)) setDeleteTarget(null);
  };

  return (
    <div class="rr-stack">
      <Panel
        title="Runner Memory"
        hint="Verified machine-specific operational memory for the selected Runner. Models query this before rediscovery or trial-and-error; only stable reusable facts and procedures belong here."
        actions={
          <Button
            disabled={state.busy || !state.selectedRunner}
            onClick={event => createNew(event.currentTarget)}
          >
            New memory
          </Button>
        }
      >
        <div class="learning-scope-explainer">
          <p><strong>Runner-owned only.</strong> Every record belongs to the selected Runner and is not automatically shared with other machines or repositories.</p>
          <p>Full text stays on this Runner. Semantic retrieval may use Cloudflare embeddings/vector indexing, while model search returns only bounded relevant snippets.</p>
        </div>

        <div
          ref={editor}
          class="learning-editor rr-stack"
          aria-label={editingId() ? 'Edit Runner Memory' : 'Create Runner Memory'}
        >
          <div class="learning-editor__heading">
            <div>
              <h3 class="rr-panel__title">{editingId() ? 'Edit Runner Memory' : 'Create Runner Memory'}</h3>
              <Show when={editingId()}>
                {id => <p class="rr-field__hint">Record ID is immutable while editing: <code>{id()}</code></p>}
              </Show>
            </div>
            <Show when={editingId()}>
              <Button disabled={state.busy} onClick={() => resetEditor(true)}>Cancel edit</Button>
            </Show>
          </div>

          <TextArea
            label="Memory content"
            value={content()}
            onValue={setContent}
            rows={5}
            placeholder="Record a verified machine-specific fact or procedure."
            hint="Keep only durable knowledge that prevents future rediscovery. Do not store transient output, credentials, secrets, or noisy observations."
            disabled={state.busy}
          />

          <TextInput
            label="Tags"
            value={tags()}
            onValue={setTags}
            placeholder="browser, player, windows"
            hint="Comma-separated retrieval hints. Empty entries and exact duplicates are removed before saving."
            disabled={state.busy}
          />

          <div class="rr-item__actions">
            <Button
              variant="primary"
              disabled={state.busy || !content().trim()}
              onClick={() => void save()}
            >
              {editingId() ? 'Save memory changes' : 'Create memory'}
            </Button>
            <Show when={!editingId() && (content() || tags())}>
              <Button disabled={state.busy} onClick={() => resetEditor(false)}>Clear</Button>
            </Show>
          </div>
        </div>

        <Show
          when={state.runnerMemory}
          fallback={
            <p class="rr-empty">
              {state.busy
                ? 'Loading Runner Memory…'
                : state.error
                  ? 'Runner Memory is temporarily unavailable. Developer will retry on the next live state update.'
                  : 'Runner Memory has not been loaded yet.'}
            </p>
          }
        >
          {snapshot => (
            <Show
              when={snapshot().memories.length > 0}
              fallback={<p class="rr-empty">No operational memory is recorded for this Runner.</p>}
            >
              <ul class="rr-list" aria-label="Runner Memory records">
                <For each={snapshot().memories}>
                  {item => (
                    <li class="rr-item learning-item">
                      <div class="rr-item__main learning-item__main">
                        <p class="learning-content" dir="auto">{item.content}</p>
                        <div class="learning-meta">
                          <Badge tone="ok">Runner · <bdi dir="ltr">{item.runner}</bdi></Badge>
                          <span class="rr-item__detail">Updated {new Date(item.updated_at).toLocaleString()}</span>
                          <span class="rr-item__detail">ID: <bdi class="rr-machine-inline" dir="ltr">{item.id}</bdi></span>
                        </div>
                        <Show
                          when={item.tags.length > 0}
                          fallback={<span class="rr-item__detail">No tags</span>}
                        >
                          <div class="learning-tags" aria-label="Runner Memory tags">
                            <For each={item.tags}>{tag => <Badge><bdi dir="auto">{tag}</bdi></Badge>}</For>
                          </div>
                        </Show>
                      </div>
                      <div class="rr-item__actions">
                        <Button disabled={state.busy} onClick={event => edit(item, event.currentTarget)}>
                          Edit
                        </Button>
                        <Button variant="danger" disabled={state.busy} onClick={() => setDeleteTarget(item)}>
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
          <Dialog title="Delete Runner Memory permanently?" onClose={() => setDeleteTarget(null)}>
            <div class="rr-stack">
              <p>This permanently removes exactly this record from Runner <bdi dir="ltr">{target().runner}</bdi>.</p>
              <div class="learning-delete-summary">
                <p class="learning-content" dir="auto">{target().content}</p>
                <p><strong>ID:</strong> <code>{target().id}</code></p>
              </div>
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
