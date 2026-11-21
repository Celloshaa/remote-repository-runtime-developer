export interface DesktopFolderSelection {
  path: string;
  namespace: 'windows' | 'wsl';
  distribution?: string | null;
  display: string;
}

export interface DesktopContext {
  surface: 'desktop';
  runner: string;
  capabilities: string[];
}

export interface DesktopConnectionProfile {
  profile: {
    issuer: string;
    resource: string;
    clientId: string;
    key: string;
  };
  state: 'ready' | 'reauthentication_required';
  updatedAtUnixSeconds: number;
  lastFailure?: string | null;
}

export interface DesktopConnectionProfiles {
  kind: 'connection_profiles';
  profiles: DesktopConnectionProfile[];
}

export interface DesktopNetworkMutation {
  mode: 'system' | 'direct' | 'manual';
  tunnel_protocol: 'auto' | 'http2' | 'quic';
  manual?: {
    scheme: 'http' | 'https';
    host: string;
    port: number;
    username?: string;
    bypass: string[];
  };
  preserve_manual?: boolean;
  password?: string;
  clear_password?: boolean;
}

interface WebViewMessageEvent {
  data: unknown;
}

interface DesktopWebView {
  postMessage(message: unknown): void;
  addEventListener(type: 'message', handler: (event: WebViewMessageEvent) => void): void;
}

interface DesktopResponse {
  type: 'developer.desktop.response';
  id: string;
  ok: boolean;
  result?: unknown;
  error?: string | null;
}

export interface DesktopActivityEvent {
  channel: 'activity';
  subscription_id: string;
  state: 'open' | 'changed' | 'reconnecting';
  revision?: string;
  data?: string;
}

export interface DesktopOwnerEvent {
  channel: 'owner';
  subscription_id: string;
  state: 'open' | 'changed' | 'reconnecting';
  revision?: string;
  data?: string;
}

interface DesktopEventEnvelope {
  type: 'developer.desktop.event';
  event: DesktopActivityEvent | DesktopOwnerEvent;
}

export interface DesktopActivityCallbacks {
  onOpen(): void;
  onChanged(data: string, revision: string): void;
  onReconnecting(): void;
  onError(error: Error): void;
}

export interface DesktopOwnerCallbacks {
  onOpen(): void;
  onChanged(data: string | undefined, revision: string): void;
  onReconnecting(): void;
  onError(error: Error): void;
}

interface PendingRequest {
  resolve(value: unknown): void;
  reject(reason: Error): void;
}

const pending = new Map<string, PendingRequest>();
const activitySubscriptions = new Map<string, DesktopActivityCallbacks>();
const ownerSubscriptions = new Map<string, DesktopOwnerCallbacks>();
let listenerInstalled = false;

let lifecycleCleanupInstalled = false;

function ensureLifecycleCleanup(): void {
  if (lifecycleCleanupInstalled || typeof window === 'undefined') return;
  lifecycleCleanupInstalled = true;
  window.addEventListener('pagehide', () => {
    const bridge = webView();
    if (bridge) {
      for (const subscriptionId of activitySubscriptions.keys()) {
        try {
          bridge.postMessage({
            version: 1,
            id: crypto.randomUUID(),
            action: 'activity.unsubscribe',
            payload: { subscription_id: subscriptionId },
          });
        } catch {
          // Desktop/window teardown will cancel any remaining local stream.
        }
      }
      for (const subscriptionId of ownerSubscriptions.keys()) {
        try {
          bridge.postMessage({
            version: 1,
            id: crypto.randomUUID(),
            action: 'owner.unsubscribe',
            payload: { subscription_id: subscriptionId },
          });
        } catch {
          // Desktop/window teardown will cancel any remaining local stream.
        }
      }
    }
    const error = new Error('Developer Desktop view closed before the local request completed.');
    for (const request of pending.values()) request.reject(error);
    pending.clear();
    activitySubscriptions.clear();
    ownerSubscriptions.clear();
  });
}

function webView(): DesktopWebView | null {
  if (typeof window === 'undefined') return null;
  const candidate = (window as unknown as {
    chrome?: { webview?: DesktopWebView };
  }).chrome?.webview;
  return candidate ?? null;
}

function isDesktopResponse(value: unknown): value is DesktopResponse {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) return false;
  const candidate = value as Record<string, unknown>;
  return candidate.type === 'developer.desktop.response'
    && typeof candidate.id === 'string'
    && typeof candidate.ok === 'boolean';
}

function isDesktopEvent(value: unknown): value is DesktopEventEnvelope {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) return false;
  const candidate = value as Record<string, unknown>;
  if (candidate.type !== 'developer.desktop.event'
    || candidate.event === null
    || typeof candidate.event !== 'object'
    || Array.isArray(candidate.event)) return false;
  const event = candidate.event as Record<string, unknown>;
  const channel = event.channel;
  const states = channel === 'activity'
    ? ['open', 'changed', 'reconnecting']
    : channel === 'owner'
      ? ['open', 'changed', 'reconnecting']
      : [];
  return states.includes(String(event.state))
    && typeof event.subscription_id === 'string'
    && (event.revision === undefined || typeof event.revision === 'string')
    && (event.data === undefined || typeof event.data === 'string');
}

function ensureListener(): void {
  const bridge = webView();
  if (!bridge || listenerInstalled) return;
  bridge.addEventListener('message', (event) => {

    if (isDesktopEvent(event.data)) {
      const streamEvent = event.data.event;
      if (streamEvent.channel === 'activity') {
        const callbacks = activitySubscriptions.get(streamEvent.subscription_id);
        if (!callbacks) return;
        if (streamEvent.state === 'open') callbacks.onOpen();
        else if (streamEvent.state === 'reconnecting') callbacks.onReconnecting();
        else if (typeof streamEvent.data === 'string' && typeof streamEvent.revision === 'string') {
          callbacks.onChanged(streamEvent.data, streamEvent.revision);
        }
      } else {
        const callbacks = ownerSubscriptions.get(streamEvent.subscription_id);
        if (!callbacks) return;
        if (streamEvent.state === 'open') callbacks.onOpen();
        else if (streamEvent.state === 'reconnecting') callbacks.onReconnecting();
        else if (typeof streamEvent.revision === 'string') {
          callbacks.onChanged(streamEvent.data, streamEvent.revision);
        }
      }
      return;
    }
    if (!isDesktopResponse(event.data)) return;
    const request = pending.get(event.data.id);
    if (!request) return;
    pending.delete(event.data.id);
    if (event.data.ok) {
      request.resolve(event.data.result);
    } else {
      request.reject(new Error(
        typeof event.data.error === 'string' && event.data.error
          ? event.data.error
          : 'Developer Desktop request failed.',
      ));
    }
  });
  listenerInstalled = true;
}

async function request<T>(action: string, payload?: unknown): Promise<T> {
  const bridge = webView();
  if (!bridge) throw new Error('This action is available only in Developer Desktop.');
  ensureListener();
  ensureLifecycleCleanup();
  const id = crypto.randomUUID();
  const response = new Promise<unknown>((resolve, reject) => {
    pending.set(id, { resolve, reject });
  });
  try {
    bridge.postMessage({
      version: 1,
      id,
      action,
      ...(payload === undefined ? {} : { payload }),
    });
  } catch (cause) {
    pending.delete(id);
    throw cause;
  }
  return await response as T;
}

export function desktopAvailable(): boolean {
  return webView() !== null;
}

export function observeDesktopActivity(
  runner: string,
  project: string,
  session: string | null | undefined,
  after: string,
  callbacks: DesktopActivityCallbacks,
  turnId?: string,
): { close(): void } {
  const bridge = webView();
  if (!bridge) throw new Error('Desktop repository-history streaming requires Developer Desktop.');
  ensureListener();
  const subscriptionId = crypto.randomUUID();
  let closed = false;
  activitySubscriptions.set(subscriptionId, callbacks);
  void request<{ subscribed: boolean }>('activity.subscribe', {
    subscription_id: subscriptionId,
    runner,
    project,
    session: session ?? null,
    after,
    ...(turnId ? { turn_id: turnId } : {}),
  }).catch(cause => {
    if (closed) return;
    closed = true;
    activitySubscriptions.delete(subscriptionId);
    callbacks.onError(cause instanceof Error ? cause : new Error('Desktop repository-history subscription failed.'));
  });
  return {
    close() {
      if (closed) return;
      closed = true;
      activitySubscriptions.delete(subscriptionId);
      void request<{ unsubscribed: boolean }>('activity.unsubscribe', {
        subscription_id: subscriptionId,
      }).catch(() => {
        // Closing a local UI subscription is best-effort; Desktop lifecycle also cancels it.
      });
    },
  };
}


export function observeDesktopOwner(
  runner: string,
  callbacks: DesktopOwnerCallbacks,
): { close(): void } {
  const bridge = webView();
  if (!bridge) throw new Error('Desktop owner streaming requires Developer Desktop.');
  ensureListener();
  const subscriptionId = crypto.randomUUID();
  let closed = false;
  ownerSubscriptions.set(subscriptionId, callbacks);
  void request<{ subscribed: boolean }>('owner.subscribe', {
    subscription_id: subscriptionId,
    runner,
  }).catch(cause => {
    if (closed) return;
    closed = true;
    ownerSubscriptions.delete(subscriptionId);
    callbacks.onError(cause instanceof Error ? cause : new Error('Desktop owner subscription failed.'));
  });
  return {
    close() {
      if (closed) return;
      closed = true;
      ownerSubscriptions.delete(subscriptionId);
      void request<{ unsubscribed: boolean }>('owner.unsubscribe', {
        subscription_id: subscriptionId,
      }).catch(() => {
        // Desktop lifecycle also cancels local owner subscriptions.
      });
    },
  };
}

export function readDesktopContext(): Promise<DesktopContext> {
  return request<DesktopContext>('desktop.context');
}

export function pickRepositoryFolder(): Promise<DesktopFolderSelection | null> {
  return request<DesktopFolderSelection | null>('folder.pick');
}

export function pickRepositoryRoot(): Promise<DesktopFolderSelection | null> {
  return request<DesktopFolderSelection | null>('folder.pickRepositoryRoot');
}

export function pickArtifactRoot(): Promise<DesktopFolderSelection | null> {
  return request<DesktopFolderSelection | null>('folder.pickArtifactRoot');
}

export function readDesktopAgentStatus(): Promise<unknown> {
  return request<unknown>('agent.status');
}

export function readDesktopConnectionHealth(): Promise<unknown> {
  return request<unknown>('connection.health');
}

export function reconnectDesktopTunnel(): Promise<unknown> {
  return request<unknown>('agent.reconnectTunnel');
}

export function reconcileDesktopRemoteRelease(): Promise<unknown> {
  return request<unknown>('agent.reconcileRemoteRelease');
}

export function restartDesktopAgent(): Promise<unknown> {
  return request<unknown>('agent.restart');
}

export function applyDesktopNetworkSettings(mutation: DesktopNetworkMutation): Promise<unknown> {
  return request<unknown>('network.apply', mutation);
}

export function showDesktopNotification(title: string, body?: string): Promise<{ shown: boolean }> {
  return request<{ shown: boolean }>('notification.show', { title, body });
}

export function showDesktopWindow(): Promise<{ shown: boolean }> {
  return request<{ shown: boolean }>('window.show');
}

export function setDesktopConnectionHealthState(state: string): Promise<{ state: string }> {
  return request<{ state: string }>('window.connectionHealth', { state });
}

export function setDesktopTheme(theme: 'system' | 'light' | 'dark'): Promise<{ theme: string }> {
  return request<{ theme: string }>('theme.set', { theme });
}


export interface CloudflareCurrentRemote {
  configured: boolean;
  account_id?: string;
  zone_id?: string;
  zone_name?: string;
  public_origin?: string;
  runner_origin?: string;
  worker_script?: string;
  tunnel_name?: string;
}

export interface CloudflareAccountSummary {
  id: string;
  name: string;
}

export interface CloudflareZoneSummary {
  id: string;
  name: string;
}

export interface CloudflarePlanSummary {
  public_origin: string;
  runner_origin: string;
  worker_script: string;
  tunnel_name: string;
  slug: string;
  listen: string;
}

export interface CloudflareProfileInput {
  id: string;
  label: string;
  account_name: string;
}

export interface CloudflareProfileSummary {
  activation_ready: boolean;
  id: string;
  label: string;
  account_id: string;
  account_name: string;
  zone_id: string;
  zone_name: string;
  public_origin: string;
  runner_origin: string;
  tunnel_name: string;
  tunnel_id: string;
  worker_script: string;
  active: boolean;
  updated_at: number;
}

export interface CloudflareProfilesSnapshot {
  kind: 'cloudflare_profiles';
  profiles: CloudflareProfileSummary[];
}

export function readCloudflareProfiles(): Promise<CloudflareProfilesSnapshot> {
  return request<CloudflareProfilesSnapshot>('onboarding.profiles');
}

export function activateCloudflareProfile(profile_id: string): Promise<CloudflareProfilesSnapshot> {
  return request<CloudflareProfilesSnapshot>('onboarding.profile.activate', { profile_id });
}

export interface CloudflareOnboardingStatus {
  kind: 'status';
  current: CloudflareCurrentRemote;
}

export interface CloudflareAccountsDiscovery {
  kind: 'accounts';
  accounts: CloudflareAccountSummary[];
  current: CloudflareCurrentRemote;
}

export function discoverCloudflareAccounts(api_token: string): Promise<CloudflareAccountsDiscovery> {
  return request<CloudflareAccountsDiscovery>('onboarding.accounts', { api_token });
}

export interface CloudflareTunnelSummary {
  id: string;
  name: string;
  owned: boolean;
  empty: boolean;
  reusable: boolean;
}

export interface CloudflareDiscovery {
  kind: 'discover';
  account: CloudflareAccountSummary;
  zones: CloudflareZoneSummary[];
  tunnels: CloudflareTunnelSummary[];
  current: CloudflareCurrentRemote;
}

export interface CloudflarePreview {
  kind: 'preview';
  account: CloudflareAccountSummary;
  zone: CloudflareZoneSummary;
  plan: CloudflarePlanSummary;
  current: CloudflareCurrentRemote;
  permissions_verified: boolean;
  previous_resources_preserved: boolean;
}

export interface CloudflareProvisioned {
  kind: 'provisioned';
  account: CloudflareAccountSummary;
  zone: CloudflareZoneSummary;
  plan: CloudflarePlanSummary;
  previous_resources_preserved: boolean;
  requires_agent_reload: boolean;
  applied: boolean;
}

export interface CloudflareCredentials {
  account_id: string;
  api_token: string;
}

export interface CloudflareCandidate {
  runner_origin?: string;
  tunnel_name?: string;
  tunnel_id?: string;
}

export function readCloudflareOnboardingStatus(): Promise<CloudflareOnboardingStatus> {
  return request<CloudflareOnboardingStatus>('onboarding.status');
}

export function discoverCloudflareAccount(
  credentials: CloudflareCredentials,
): Promise<CloudflareDiscovery> {
  return request<CloudflareDiscovery>('onboarding.discover', { credentials });
}

export function previewCloudflareOnboarding(
  credentials: CloudflareCredentials,
  zone_id: string,
  candidate: CloudflareCandidate = {},
): Promise<CloudflarePreview> {
  return request<CloudflarePreview>('onboarding.preview', { credentials, zone_id, candidate });
}

export function provisionCloudflareOnboarding(
  credentials: CloudflareCredentials,
  zone_id: string,
  candidate: CloudflareCandidate = {},
  profile?: CloudflareProfileInput,
): Promise<CloudflareProvisioned> {
  return request<CloudflareProvisioned>('onboarding.provision', {
    credentials,
    zone_id,
    candidate,
    ...(profile ? { profile } : {}),
  });
}

export type DesktopCredentialKind = 'github' | 'cloudflare_api' | 'tunnel';
export type DesktopCredentialState = 'saved' | 'missing' | 'unavailable';

export interface DesktopCredentialMetadata {
  account_id: string;
  zone_id: string;
  zone_name: string;
  public_origin: string;
  runner_origin: string;
  worker_script: string;
  tunnel_name: string;
  tunnel_id: string;
  listen: string;
  slug: string;
}

export interface DesktopCredentialStatus {
  kind: 'credentials';
  metadata: DesktopCredentialMetadata;
  credentials: Record<DesktopCredentialKind, { state: DesktopCredentialState }>;
}

export function readDesktopConnectionProfiles(): Promise<DesktopConnectionProfiles> {
  return request<DesktopConnectionProfiles>('connectionProfiles.list');
}

export function authorizeDesktopConnectionProfile(
  publicOrigin: string,
  profileKey?: string,
): Promise<DesktopConnectionProfile> {
  return request<DesktopConnectionProfile>('connectionProfiles.authorize', {
    public_origin: publicOrigin,
    ...(profileKey ? { profile_key: profileKey } : {}),
  });
}

export interface DesktopCredentialReveal {
  kind: DesktopCredentialKind;
  value: string;
}

export interface DesktopCredentialValidation {
  kind: DesktopCredentialKind;
  valid: boolean;
  message: string;
}

export function readDesktopCredentialStatus(): Promise<DesktopCredentialStatus> {
  return request<DesktopCredentialStatus>('credentials.status');
}

export function revealDesktopCredential(kind: DesktopCredentialKind): Promise<DesktopCredentialReveal> {
  return request<DesktopCredentialReveal>('credentials.reveal', { kind });
}

export function validateDesktopCredential(
  kind: DesktopCredentialKind,
  value?: string,
): Promise<DesktopCredentialValidation> {
  return request<DesktopCredentialValidation>('credentials.validate', {
    kind,
    ...(value?.trim() ? { value } : {}),
  });
}

export function replaceDesktopCredential(
  kind: DesktopCredentialKind,
  value: string,
): Promise<{ kind: DesktopCredentialKind; replaced: boolean }> {
  return request<{ kind: DesktopCredentialKind; replaced: boolean }>(
    'credentials.replace',
    { kind, value },
  );
}
