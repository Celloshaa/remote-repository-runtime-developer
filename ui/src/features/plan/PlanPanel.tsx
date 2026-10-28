import { For, Show, createEffect, createMemo, createSignal, onCleanup } from 'solid-js';
import type { JSX } from 'solid-js';
import { Button } from '../../design/primitives/Button';
import type { AppStore } from '../../app/store';
import { blocked, layout, NODE_HEIGHT, NODE_WIDTH, prerequisites, tasksOf, workstreams } from './model';
import type { Task } from './model';
import './plan.css';

const statusLabel = (status: string): string => ({ completed: 'Done', in_progress: 'In progress', pending: 'Pending' }[status] ?? status);

export function PlanPanel(props: { store: AppStore }): JSX.Element {
  const state = props.store.state;
  const initial = new URLSearchParams(location.hash.split('?')[1] ?? '');
  const [query, setQuery] = createSignal('');
  const [filter, setFilter] = createSignal('all');
  const [stream, setStream] = createSignal(initial.get('stream') ?? 'all');
  const [selected, setSelected] = createSignal(initial.get('task') ?? '');
  const [view, setView] = createSignal<'graph' | 'list'>('graph');
  const [outline, setOutline] = createSignal(false);
  const [camera, setCamera] = createSignal({ x: 28, y: 28, scale: 1 });
  const [copied, setCopied] = createSignal(false);
  const [size, setSize] = createSignal({width:1,height:1});
  let viewport!: HTMLDivElement;
  let drag: { id: number; x: number; y: number; startX: number; startY: number } | null = null;
  let firstFit = true;
  const tasks = createMemo(() => tasksOf(state.plan?.project === state.planProject ? state.plan : null));
  const byId = createMemo(() => new Map(tasks().map(task => [task.id, task])));
  const groups = createMemo(() => workstreams(tasks()));
  const current = createMemo(() => tasks().filter(task => task.status === 'in_progress'));
  const done = createMemo(() => tasks().filter(task => task.status === 'completed').length);
  const remaining = createMemo(() => tasks().length - done());
  const selectedTask = createMemo(() => byId().get(selected()));
  const streamTasks = createMemo(() => groups().find(group => group.id === stream())?.tasks ?? tasks());
  const matches = (task: Task): boolean =>
    (!query() || [task.name, task.description ?? '', task.id].join(' ').toLowerCase().includes(query().toLowerCase())) &&
    (filter() === 'all' || (filter() === 'blocked' ? blocked(task, byId()) : task.status === filter()));
  const visibleTasks = createMemo(() => streamTasks().filter(matches));
  // Filters dim graph nodes instead of hiding prerequisite context or silently capping the plan.
  const diagram = createMemo(() => layout(streamTasks()));
  const neighbors = createMemo(() => new Set([
    selected(), ...prerequisites(selectedTask() ?? { dependencies: [] } as unknown as Task),
    ...tasks().filter(task => prerequisites(task).includes(selected())).map(task => task.id),
  ]));
  const missing = createMemo(() => streamTasks().flatMap(task => prerequisites(task).filter(id => !byId().has(id))));
  const share = (): void => {
    const params = new URLSearchParams({ repository: state.workspacePath ?? '', view: 'plan', plan: state.planDocument, runner: state.selectedRunner ?? '' });
    if (selected()) params.set('task', selected());
    if (stream() !== 'all') params.set('stream', stream());
    history.replaceState(null, '', '#workspace?' + params.toString());
  };
  const choose = (id: string): void => {
    if (id && !streamTasks().some(task => task.id === id) && byId().has(id)) {
      setStream(groups().find(group => group.tasks.some(task => task.id === id))?.id ?? 'all');
      queueMicrotask(() => focus(id));
    }
    setSelected(id); share();
  };
  const fit = (): void => {
    if (!viewport) return;
    const graph = diagram(), width = viewport.clientWidth, height = viewport.clientHeight;
    if (width <= 48 || height <= 48) return;
    const scale = Math.min((width - 48) / graph.width, (height - 48) / graph.height, 1);
    setCamera({ scale, x: (width - graph.width * scale) / 2, y: (height - graph.height * scale) / 2 });
  };
  const zoom = (factor: number, point?: { x: number; y: number }): void => {
    const before = camera();
    // Presentation controls only: no restriction on task count, edges or available source data.
    const scale = Math.max(0.04, Math.min(4, before.scale * factor));
    const anchor = point ?? { x: viewport.clientWidth / 2, y: viewport.clientHeight / 2 };
    setCamera({ scale, x: anchor.x - (anchor.x - before.x) * scale / before.scale, y: anchor.y - (anchor.y - before.y) * scale / before.scale });
  };
  const focus = (id: string): void => {
    const task = diagram().nodes.find(node => node.id === id);
    if (!task || !viewport) return;
    setCamera({ scale: 1, x: viewport.clientWidth / 2 - task.x, y: viewport.clientHeight / 2 - task.y });
  };
  const selectStream = (id: string): void => { setStream(id); share(); queueMicrotask(fit); };
  const load = async (project: string, plan = 'current'): Promise<void> => {
    firstFit = true; setSelected(''); setStream('all'); setQuery(''); setFilter('all');
    await props.store.loadPlan(project, plan, true); share();
  };
  const restoreSelection = (): void => {
    const params = new URLSearchParams(location.hash.split('?')[1] ?? '');
    if (params.get('view') !== 'plan' || params.get('repository') !== state.workspacePath) return;
    setStream(params.get('stream') ?? 'all');
    setSelected(params.get('task') ?? '');
  };
  window.addEventListener('popstate', restoreSelection);
  window.addEventListener('hashchange', restoreSelection);
  onCleanup(() => {
    window.removeEventListener('popstate', restoreSelection);
    window.removeEventListener('hashchange', restoreSelection);
    props.store.stopPlanObservation();
  });
  createEffect(() => {
    if (!tasks().length || !firstFit) return;
    const task = selected() ? byId().get(selected()) : current()[0];
    if (selected() && !task) return;
    firstFit = false;
    if (task) {
      setSelected(task.id);
    }
    queueMicrotask(() => { fit(); share(); });
  });
  const pointerDown: JSX.EventHandler<HTMLDivElement, PointerEvent> = event => {
    if ((event.target as Element).closest('button, [role=button]')) return;
    const c = camera();
    drag = { id: event.pointerId, x: event.clientX, y: event.clientY, startX: c.x, startY: c.y };
    event.currentTarget.setPointerCapture(event.pointerId);
  };
  const pointerMove: JSX.EventHandler<HTMLDivElement, PointerEvent> = event => {
    if (!drag || drag.id !== event.pointerId) return;
    setCamera({ ...camera(), x: drag.startX + event.clientX - drag.x, y: drag.startY + event.clientY - drag.y });
  };
  const keys: JSX.EventHandler<HTMLDivElement, KeyboardEvent> = event => {
    if (event.target !== event.currentTarget) return;
    const moves: Record<string, [number, number]> = { ArrowLeft: [60,0], ArrowRight: [-60,0], ArrowUp: [0,60], ArrowDown: [0,-60] };
    if (moves[event.key]) { event.preventDefault(); const [x,y] = moves[event.key]; setCamera({ ...camera(), x: camera().x+x, y: camera().y+y }); }
    if (event.key === '+' || event.key === '=') zoom(1.25);
    if (event.key === '-') zoom(0.8);
    if (event.key.toLowerCase() === 'f') fit();
    if (event.key === 'Escape') choose('');
  };
  const detail = (label: string, value: unknown): JSX.Element => <Show when={typeof value === 'string' && value.length}>
    <section class="plan-detail-section"><h4>{label}</h4><p class="plan-prose" dir="auto">{String(value)}</p></section>
  </Show>;

  return <section class="plan-workspace" aria-label="Repository plan workspace">
    <header class="plan-heading">
      <div><h2>Plan explorer</h2>
        <p class="plan-subtitle">The complete dependency map. Directly from your persisted Shrimp plan.</p></div>
      <div class="plan-live" data-state={state.planConnection} role="status">
        <span class="plan-live-dot" />{({ live: 'Live · file changes', history: 'Snapshot', loading: 'Connecting', paused: 'Updates paused', idle: 'Not observing' }[state.planConnection])}
        <Button onClick={() => void props.store.loadPlan(undefined, undefined, true)}>Reconnect / refresh</Button>
      </div>
    </header>
    <div class="plan-selectors">
      <label>Persisted plan<select aria-label="Persisted plan" value={state.planDocument} onChange={e => void load(state.planProject!, e.currentTarget.value)}>
        <For each={state.plan?.plans ?? [{ id: 'current', label: 'Current plan', updated_at: 0 }]}>{plan =>
          <option value={plan.id} selected={state.planDocument===plan.id}>{plan.id === 'current' ? 'Current plan' : 'Archived · ' + plan.label}</option>}</For>
      </select></label>
      <label>Workstream<select aria-label="Workstream" value={stream()} onChange={e => selectStream(e.currentTarget.value)}>
        <option value="all">All workstreams · {groups().length}</option>
        <For each={groups()}>{group => <option value={group.id} selected={stream()===group.id}>{group.label} · {group.tasks.length}</option>}</For>
      </select></label>
      <Button onClick={() => { share(); void navigator.clipboard.writeText(location.href).then(() => setCopied(true)).catch(() => setCopied(false)); }}>{copied() ? 'Link copied' : 'Copy view link'}</Button>
    </div>
    <Show when={state.planError}><div role="alert" class="plan-alert" dir="auto">{state.planError} <span>The last received plan remains visible. Reconnect to resume.</span></div></Show>
    <Show when={state.plan} fallback={<p class="rr-empty">{state.projects?.length ? 'Loading the persisted plan…' : 'Register a repository on this Runner to inspect its plan.'}</p>}>
      <div class="plan-overview">
        <div class="plan-stat"><strong>{tasks().length}</strong><span>Total tasks</span></div>
        <div class="plan-stat plan-stat-done"><strong>{done()}</strong><span>Completed</span></div>
        <div class="plan-stat"><strong>{remaining()}</strong><span>Remaining</span></div>
        <div class="plan-stat plan-stat-current"><strong>{current().length}</strong><span>In progress</span></div>
        <div class="plan-progress"><div class="plan-progress-label"><span>Plan completion</span><strong>{tasks().length ? Math.round(done()/tasks().length*100) : 0}%</strong></div>
          <progress max={tasks().length || 1} value={done()} aria-label="Plan completion" /></div>
      </div>
      <div class="plan-current"><span class="plan-current-label">CURRENT WORK</span>
        <Show when={current().length} fallback={<span>No task is marked in progress in this Shrimp snapshot.</span>}>
          <For each={current()}>{task => <button onClick={() => { choose(task.id); const group=groups().find(g=>g.tasks.some(t=>t.id===task.id)); if(group) setStream(group.id); queueMicrotask(()=>focus(task.id)); }}><span dir="auto">{task.name}</span><span class="rr-machine-inline" dir="ltr">↗</span></button>}</For>
        </Show>
      </div>
      <Show when={missing().length}><p class="plan-alert">This snapshot references {new Set(missing()).size} unavailable prerequisite(s). Dashed nodes preserve that missing context.</p></Show>
      <div class="plan-toolbar">
        <input type="search" aria-label="Search tasks" placeholder="Search tasks, descriptions or IDs…" value={query()} onInput={e=>setQuery(e.currentTarget.value)} />
        <select aria-label="Task status filter" value={filter()} onChange={e=>setFilter(e.currentTarget.value)}>
          <option value="all">All statuses</option><option value="in_progress">In progress</option><option value="pending">Pending</option><option value="blocked">Blocked by prerequisites</option><option value="completed">Completed</option>
        </select>
        <span class="plan-match-count">{visibleTasks().length} matches</span>
        <div class="plan-view-switch"><Button aria-pressed={view()==='graph'} onClick={()=>setView('graph')}>Graph</Button><Button aria-pressed={view()==='list'} onClick={()=>setView('list')}>List</Button></div>
        <Button class="plan-outline-toggle" aria-expanded={outline()} onClick={()=>setOutline(!outline())}>Tasks</Button>
      </div>
      <Show when={tasks().length} fallback={<div class="plan-empty"><h3>No tasks yet</h3><p>{state.plan?.exists ? 'The selected Shrimp plan is empty.' : 'No persisted tasks.json exists yet. Plan with Shrimp to populate this view.'}</p></div>}>
        <div class="plan-body" classList={{ 'plan-outline-open': outline(), 'plan-list-mode': view()==='list' }}>
          <aside class="plan-outline" aria-label="Task outline"><div class="plan-rail-heading">TASKS <span>{visibleTasks().length}</span></div>
            <Show when={visibleTasks().length} fallback={<p class="rr-empty">No tasks match these filters.</p>}>
              <For each={visibleTasks()}>{task => <button class="plan-outline-task" classList={{ 'is-selected': selected()===task.id }} onClick={()=>{choose(task.id);focus(task.id);setOutline(false);}}>
                <span class={'plan-status-mark status-'+task.status} /><span><strong dir="auto">{task.name}</strong><small dir="ltr">{blocked(task,byId())?'Blocked':statusLabel(task.status)}</small></span>
              </button>}</For>
            </Show>
          </aside>
          <div class="plan-canvas" ref={node=>{viewport=node;const observer=new ResizeObserver(()=>{setSize({width:node.clientWidth,height:node.clientHeight});fit();});observer.observe(node);onCleanup(()=>observer.disconnect());}} tabindex="0" role="region" aria-label="Dependency graph; arrows pan, plus/minus zoom, F fits, Escape clears selection"
            onPointerDown={pointerDown} onPointerMove={pointerMove} onPointerUp={()=>drag=null} onPointerCancel={()=>drag=null}
            onKeyDown={keys} onWheel={e=>{if (!e.ctrlKey && !e.metaKey) return;e.preventDefault();const r=viewport.getBoundingClientRect();zoom(Math.exp(-e.deltaY*0.0015),{x:e.clientX-r.left,y:e.clientY-r.top});}}>
            <svg class="plan-graph" width="100%" height="100%" aria-label="Task dependency graph">
              <defs><marker id="plan-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path d="M 0 0 L 10 5 L 0 10 z" /></marker></defs>
              <g transform={'translate('+camera().x+' '+camera().y+') scale('+camera().scale+')'}>
                <For each={diagram().edges}>{edge=><path class="plan-edge" classList={{ 'is-related': selected()===edge.from || selected()===edge.to }}
                  d={'M '+edge.points.map((p:{x:number;y:number})=>p.x+' '+p.y).join(' L ')} marker-end="url(#plan-arrow)" />}</For>
                <For each={diagram().nodes}>{node=>{
                  const task=()=>byId().get(node.id);
                  return <foreignObject x={node.x-NODE_WIDTH/2} y={node.y-NODE_HEIGHT/2} width={NODE_WIDTH} height={NODE_HEIGHT}>
                    <button class={'plan-node status-'+(task()?.status ?? 'missing')} data-task-id={node.id}
                      classList={{ 'is-selected':selected()===node.id, 'is-dimmed':!!task()&&!matches(task()!), 'is-neighbor':!!selected()&&neighbors().has(node.id) }}
                      onClick={()=>choose(node.id)} title={task()?.name ?? 'Unavailable prerequisite '+node.id}>
                      <span class="plan-node-meta" dir="ltr"><span>{task() ? (blocked(task()!,byId())?'Blocked':statusLabel(task()!.status)):'Unavailable prerequisite'}</span><span>{node.id.slice(0,8)}</span></span>
                      <strong dir={task() ? 'auto' : 'ltr'}>{task()?.name ?? node.id}</strong>
                      <span class="plan-node-foot">{task() ? prerequisites(task()!).length+' prerequisite(s)' : 'Not stored in this snapshot'}<span>↗</span></span>
                    </button>
                  </foreignObject>;
                }}</For>
              </g>
            </svg>
            <div class="plan-canvas-top"><span>DEPENDENCIES →</span><span>{diagram().nodes.length} nodes · {diagram().edges.length} links</span></div>
            <div class="plan-zoom-controls"><Button aria-label="Zoom in" onClick={()=>zoom(1.25)}>+</Button><span>{Math.round(camera().scale*100)}%</span><Button aria-label="Zoom out" onClick={()=>zoom(0.8)}>−</Button><Button onClick={fit}>Fit</Button><Button onClick={()=>selected()&&focus(selected())}>Focus</Button></div>
            <svg class="plan-minimap" role="button" tabindex="0" aria-label="Plan minimap; click to navigate, Enter fits" viewBox={'0 0 '+diagram().width+' '+diagram().height}
              onKeyDown={e=>{if(e.key==='Enter')fit();}}
              onClick={e=>{const matrix=e.currentTarget.getScreenCTM();if(!matrix)return;const point=new DOMPoint(e.clientX,e.clientY).matrixTransform(matrix.inverse());setCamera({...camera(),x:viewport.clientWidth/2-point.x*camera().scale,y:viewport.clientHeight/2-point.y*camera().scale});}}>
              <For each={diagram().nodes}>{node=><rect x={node.x-NODE_WIDTH/2} y={node.y-NODE_HEIGHT/2} width={NODE_WIDTH} height={NODE_HEIGHT} class={'status-'+(byId().get(node.id)?.status ?? 'missing')} />}</For>
              <rect class="plan-minimap-viewport" x={-camera().x/camera().scale} y={-camera().y/camera().scale} width={size().width/camera().scale} height={size().height/camera().scale} />
            </svg>
            <div class="plan-canvas-legend"><span class="status-completed">● Done</span><span class="status-in_progress">● In progress</span><span class="status-pending">● Pending</span><span>Drag to pan · scroll to zoom</span></div>
          </div>
          <aside class="plan-inspector" aria-label="Task details">
            <Show when={selectedTask()} fallback={<div class="plan-inspector-empty"><span>↗</span><h3>{selected() ? 'Exact task unavailable' : 'Explore a task'}</h3><p>{selected() ? `Task ${selected()} is not in this displayed document. Its identity has not been replaced.` : 'Select a node or a task from the outline to inspect its goal, prerequisites, acceptance criteria and latest result.'}</p></div>}>
              {task=><><div class="plan-rail-heading">TASK INSPECTOR<Button aria-label="Close task details" onClick={()=>choose('')}>×</Button></div>
                <div class="plan-inspector-heading"><span class={'plan-detail-status status-'+task().status} dir="ltr">{blocked(task(),byId())?'Blocked':statusLabel(task().status)}</span><h3 dir="auto">{task().name}</h3><code>{task().id}</code></div>
                <Button onClick={() => props.store.activityLink(task().id, null)}>View task activity</Button>
                <Show when={state.activity?.project === props.store.workspaceProject()?.name && state.activity?.spans.some(span => span.task_id === task().id)}><p class="plan-updated">Recorded activity available · last observed session</p></Show>
                <Show when={task().updatedAt}><p class="plan-updated">Updated {new Date(task().updatedAt!).toLocaleString()}</p></Show>
                {detail('Goal',task().description)}{detail('Implementation',task().implementationGuide)}{detail('Acceptance criteria',task().verificationCriteria)}
                <section class="plan-detail-section"><h4>Prerequisites · {prerequisites(task()).length}</h4>
                  <For each={prerequisites(task())}>{id=><button class="plan-related-task" onClick={()=>choose(id)}><span dir="auto">{byId().get(id)?.name ?? 'Unavailable task '+id}</span><span class="rr-machine" dir="ltr">{statusLabel(byId().get(id)?.status ?? 'missing')} ↗</span></button>}</For>
                  <Show when={!prerequisites(task()).length}><p>No prerequisites.</p></Show>
                </section>
                <section class="plan-detail-section"><h4>Unlocks</h4><For each={tasks().filter(t=>prerequisites(t).includes(task().id))}>{next=><button class="plan-related-task" onClick={()=>choose(next.id)}><span dir="auto">{next.name}</span><span class="rr-machine" dir="ltr">{statusLabel(next.status)} ↗</span></button>}</For></section>
                {detail('Notes',task().notes)}{detail('Result / summary',task().summary)}
                <Show when={task().relatedFiles?.length}><section class="plan-detail-section"><h4>Related files</h4><For each={task().relatedFiles}>{file=><p class="plan-file"><code>{file.path}</code><span dir="auto">{file.description ?? file.type}</span></p>}</For></section></Show>
                <details class="plan-detail-section"><summary>Complete Shrimp record</summary><pre>{JSON.stringify(task(),null,2)}</pre></details>
              </>}
            </Show>
          </aside>
        </div>
      </Show>
      <footer class="plan-source"><span>SOURCE: SHRIMP · <bdi class="rr-machine-inline" dir="ltr">{state.planDocument}</bdi></span><span>Statuses are persisted task declarations, not a stream of model thoughts. No second planning store.</span></footer>
    </Show>
  </section>;
}
