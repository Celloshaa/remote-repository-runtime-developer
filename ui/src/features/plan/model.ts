import dagre from '@dagrejs/dagre';
import type { PlanSnapshot } from '../../api/plan';

export interface Task {
  id: string;
  name: string;
  status: string;
  description?: string;
  notes?: string;
  implementationGuide?: string;
  verificationCriteria?: string;
  summary?: string;
  createdAt?: string;
  updatedAt?: string;
  completedAt?: string;
  dependencies: { taskId: string }[];
  relatedFiles?: { path: string; type?: string; description?: string }[];
  [key: string]: unknown;
}
export function tasksOf(snapshot: PlanSnapshot | null): Task[] {
  return (snapshot?.tasks ?? []) as unknown as Task[];
}
export function prerequisites(task: Task): string[] {
  return (task.dependencies ?? []).map(d => d.taskId);
}
export function blocked(task: Task, all: Map<string, Task>): boolean {
  return task.status === 'pending' && prerequisites(task).some(id => all.get(id)?.status !== 'completed');
}
export function workstreams(tasks: Task[]): { id: string; label: string; tasks: Task[] }[] {
  const byId = new Map(tasks.map(task => [task.id, task]));
  const visited = new Set<string>();
  const adjacent = new Map(tasks.map(task => [task.id, new Set(prerequisites(task))]));
  for (const task of tasks) for (const id of prerequisites(task)) adjacent.get(id)?.add(task.id);
  const groups = [];
  for (const task of tasks) {
    if (visited.has(task.id)) continue;
    const members: Task[] = [], queue = [task.id];
    while (queue.length) {
      const id = queue.pop()!;
      if (visited.has(id) || !byId.has(id)) continue;
      visited.add(id); members.push(byId.get(id)!);
      queue.push(...(adjacent.get(id) ?? []));
    }
    const ids = new Set(members.map(t => t.id));
    const roots = members.filter(t => !prerequisites(t).some(id => ids.has(id)));
    groups.push({ id: members.map(t => t.id).sort()[0], label: roots[0]?.name ?? members[0].name, tasks: members });
  }
  return groups.sort((a, b) => Number(b.tasks.some(t => t.status === 'in_progress')) - Number(a.tasks.some(t => t.status === 'in_progress')));
}
export const NODE_WIDTH = 260, NODE_HEIGHT = 102;
export function layout(tasks: Task[]) {
  const graph = new dagre.graphlib.Graph().setGraph({ rankdir: 'LR', nodesep: 32, ranksep: 88, marginx: 36, marginy: 36 }).setDefaultEdgeLabel(() => ({}));
  for (const task of tasks) graph.setNode(task.id, { width: NODE_WIDTH, height: NODE_HEIGHT });
  for (const task of tasks) for (const id of prerequisites(task)) {
    if (!graph.hasNode(id)) graph.setNode(id, { width: NODE_WIDTH, height: NODE_HEIGHT, missing: true });
    graph.setEdge(id, task.id);
  }
  dagre.layout(graph);
  return {
    width: graph.graph().width ?? 1, height: graph.graph().height ?? 1,
    nodes: graph.nodes().map(id => ({ id, ...graph.node(id) })),
    edges: graph.edges().map(edge => ({ from: edge.v, to: edge.w, points: graph.edge(edge).points })),
  };
}
