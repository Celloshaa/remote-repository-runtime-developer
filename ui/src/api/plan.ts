import { callTool } from './mcp';
import { managedPath } from '../app/environment';
import type { ManageProjectsOutputPlanSnapshot } from '../types/contract';

export type PlanSnapshot = ManageProjectsOutputPlanSnapshot;

export async function readPlan(runner: string, project: string, plan: string,
  signal: AbortSignal, after?: string): Promise<PlanSnapshot> {
  const result = await callTool<PlanSnapshot>(managedPath(runner), 'manage_projects',
    { action: 'plan', project, plan, ...(after ? { after } : {}) }, { signal });
  if (result.kind !== 'ok') throw new Error(result.message);
  if (result.structured?.kind !== 'plan_snapshot') throw new Error('Malformed plan response');
  return result.structured;
}
