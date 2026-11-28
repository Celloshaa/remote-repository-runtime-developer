import type { ManageProjectsOutputRepositorySyncStatus as SyncStatus, OpenRepositoryOutput } from '../../types/contract';

export class SourceUnavailable extends Error {}
export interface HandoffResult {
  state: 'ready' | 'blocked' | 'source-unverified';
  reason: string;
  sourceUnverified: boolean;
  identity?: SyncStatus;
  targetSession?: OpenRepositoryOutput;
}
export interface HandoffPorts {
  inspect(runner: string, selector: { project: string } | { github_repository: string }): Promise<SyncStatus>;
  fetchRepository(runner: string, project: string): Promise<void>;
  clone(runner: string, githubRepository: string): Promise<{ project: string }>;
  pushRepository(runner: string, project: string): Promise<void>;
  pull(runner: string, project: string): Promise<void>;
  closeSource(): Promise<void>;
  openTarget(runner: string, repository: string): Promise<OpenRepositoryOutput>;
  progress(message: string): void;
}

export function syncBlock(status: SyncStatus, role: 'source' | 'target', identity?: SyncStatus): string | null {
  const publishableSourceAhead = role === 'source'
    && status.ahead !== null
    && status.ahead > 0
    && status.behind === 0
    && !status.dirty
    && !status.active_operations
    && Boolean(status.canonical_origin)
    && Boolean(status.branch)
    && Boolean(status.upstream);
  if (status.state === 'blocked' && !publishableSourceAhead) return status.reason;
  if (status.state === 'missing') return role === 'target' ? null : 'Source repository is missing.';
  if (status.active_operations) return 'Finish active operations and other sessions first.';
  if (role === 'target' && status.lease_held) return 'Target has a live lease; close it explicitly before handoff.';
  if (!status.canonical_origin) return 'No canonical GitHub origin; automatic continuity is unavailable.';
  if (status.dirty) return 'Local changes or conflicts exist; resolve them explicitly.';
  if (!status.branch || !status.upstream) return 'A branch with an origin upstream is required.';
  if (status.ahead === null || status.behind === null) return 'Ahead/behind state is unverified.';
  if (status.ahead > 0) {
    if (status.behind > 0) return 'Branch diverged; resolve it explicitly.';
    if (role === 'target') return 'Target branch is ahead; publish or resolve it explicitly.';
  }
  if (identity && (status.canonical_origin !== identity.canonical_origin || status.branch !== identity.branch || status.upstream !== identity.upstream)) {
    return 'Canonical GitHub origin, active branch or upstream differs; select the matching branch explicitly.';
  }
  return null;
}

/** Synchronous existing Git primitives only. No lease rebinding or destructive Git actions. */
export async function handoffWorkspace(input: {
  source: string; target: string; project: string; cachedIdentity: SyncStatus | null;
  allowSourceUnverified: boolean;
}, ports: HandoffPorts): Promise<HandoffResult> {
  let identity: SyncStatus | null = null;
  let sourceUnverified = false;
  let sourceClosed = false;
  const blocked = (reason: string): HandoffResult => ({ state: 'blocked', reason: sourceClosed ? `${reason} Source session has closed; reopen it explicitly if needed.` : reason, sourceUnverified, ...(identity ? { identity } : {}) });
  if (input.source === input.target) return blocked('Select a different target machine.');
  try {
    ports.progress('Inspecting source Git state');
    try {
      identity = await ports.inspect(input.source, { project: input.project });
      const reason = syncBlock(identity, 'source');
      if (reason) return blocked(`Source: ${reason}`);
      await ports.fetchRepository(input.source, input.project);
      const refreshed = await ports.inspect(input.source, { project: input.project });
      const changed = syncBlock(refreshed, 'source', identity);
      identity = refreshed;
      if (changed) return blocked(`Source: ${changed}`);
    } catch (cause) {
      if (!(cause instanceof SourceUnavailable)) throw cause;
      identity ??= input.cachedIdentity;
      if (!identity || syncBlock(identity, 'source')) return blocked('Source unavailable and no previously verified canonical branch identity is available.');
      sourceUnverified = true;
      if (!input.allowSourceUnverified) return {
        state: 'source-unverified', reason: 'Source unavailable. Its lease and unpublished changes cannot be verified. Explicitly choose whether to continue from GitHub-visible latest.', sourceUnverified, identity,
      };
    }
    if (!sourceUnverified && identity && (identity.ahead ?? 0) > 0) {
      ports.progress('Publishing committed source branch at safe handoff boundary');
      await ports.pushRepository(input.source, input.project);
      const published = await ports.inspect(input.source, { project: input.project });
      const publishedReason = syncBlock(published, 'source', identity);
      identity = published;
      if (publishedReason) return blocked(`Source after publication: ${publishedReason}`);
      if (published.ahead !== 0 || published.behind !== 0) {
        return blocked('Source publication did not reach synchronized upstream state.');
      }
    }
    if (!identity?.canonical_origin) return blocked('Canonical GitHub origin is unavailable.');
    if (!sourceUnverified) {
      ports.progress('Closing source work session at a safe boundary');
      await ports.closeSource();
      sourceClosed = true;
      const closed = await ports.inspect(input.source, { project: input.project });
      if (closed.lease_held) return blocked('Source runtime still has a live lease; target was not opened.');
      const reason = syncBlock(closed, 'source', identity);
      if (reason) return blocked(`Source changed during closure: ${reason}`);
    }
    const githubRepository = identity.canonical_origin.slice('https://github.com/'.length).replace(/\.git$/, '');
    ports.progress('Preparing target clone from GitHub');
    let target = await ports.inspect(input.target, { github_repository: githubRepository });
    const initialBlock = syncBlock(target, 'target', identity);
    if (initialBlock) return blocked(`Target: ${initialBlock}`);
    if (target.state === 'missing') {
      const cloned = await ports.clone(input.target, githubRepository);
      target = await ports.inspect(input.target, { project: cloned.project });
    }
    let reason = syncBlock(target, 'target', identity);
    if (reason || !target.project) return blocked(`Target: ${reason ?? 'No registered clone is available.'}`);
    await ports.fetchRepository(input.target, target.project);
    target = await ports.inspect(input.target, { project: target.project });
    reason = syncBlock(target, 'target', identity);
    if (reason || !target.project) return blocked(`Target: ${reason ?? 'Registration disappeared.'}`);
    if (target.behind! > 0) {
      ports.progress('Fast-forwarding clean target branch');
      await ports.pull(input.target, target.project);
      target = await ports.inspect(input.target, { project: target.project });
    }
    reason = syncBlock(target, 'target', identity);
    if (reason || target.state !== 'ready' || !target.project || !target.repository) return blocked(`Target: ${reason ?? 'Git synchronization is not ready.'}`);
    ports.progress('Opening a new target work session');
    const targetSession = await ports.openTarget(input.target, target.repository);
    if (!targetSession.lease.startsWith(`${input.target}:`)) return blocked('Target returned a lease for a different Runner.');
    return { state: 'ready', reason: sourceUnverified ? 'Ready from GitHub-visible latest; source remains unverified and its lease closure is unknown.' : 'Ready on the target machine with a new Runner-bound lease.', sourceUnverified, identity, targetSession };
  } catch (cause) {
    return blocked(cause instanceof Error ? cause.message : 'Handoff could not verify Git safety.');
  }
}
