import { createEffect, createMemo, createSignal, onCleanup, onMount, Show } from 'solid-js';
import type { JSX } from 'solid-js';
import { createAppStore } from './store';
import { Header } from '../components/Header';
import { Navigation } from '../components/Navigation';
import { Notifications } from '../components/Notifications';
import { ManagePage } from '../pages/ManagePage';
import { resolveManageSurface } from './manageSurface';
import { desktopAvailable } from './desktop';
import { CredentialCenterPanel } from '../features/machine/CredentialCenterPanel';
import { observeConnectionHealth } from '../api/connection';
import { OperationalStatus } from '../components/OperationalStatus';
import { Button } from '../design/primitives/Button';

export function App(): JSX.Element {
  const store = createAppStore();
  const productAvailable = createMemo(() => resolveManageSurface({
    desktop: desktopAvailable(),
    runnersLoaded: store.state.runnersLoaded,
    selectedRunner: store.state.selectedRunner,
    onboarding: store.state.onboarding,
    onboardingError: store.state.onboardingError,
    connectionHealth: store.state.connectionHealth,
    connectionHealthError: store.state.connectionHealthError,
  }) === 'product');
  const [navigationOpen, setNavigationOpen] = createSignal(false);
  const [narrowNavigation, setNarrowNavigation] = createSignal(false);
  let drawerWasOpen = false;
  let stopHealthObservation: (() => void) | undefined;
  let navigationMedia: MediaQueryList | undefined;

  const updateNavigationMode = (event: MediaQueryListEvent | MediaQueryList): void => {
    setNarrowNavigation(event.matches);
    if (!event.matches) setNavigationOpen(false);
  };

  const handleEscape = (event: KeyboardEvent): void => {
    if (!navigationOpen() || !narrowNavigation()) return;
    if (event.key === 'Escape') setNavigationOpen(false);
    if (event.key === 'Tab') {
      const controls = Array.from(document.querySelectorAll<HTMLElement>('.rr-nav button:not(:disabled), .rr-nav select:not(:disabled), .rr-nav a[href]'));
      const first = controls[0];
      const last = controls[controls.length - 1];
      if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus(); }
      if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus(); }
    }
  };

  const addWorkspace = (): void => {
    store.navigate('repositories');
    queueMicrotask(() => {
      const section = document.querySelector<HTMLElement>('[aria-label="Add workspace"][tabindex]');
      section?.scrollIntoView({ block: 'start' });
      section?.focus();
    });
  };

  createEffect(() => {
    const open = navigationOpen();
    const narrow = narrowNavigation();
    if (!narrow) {
      drawerWasOpen = false;
      return;
    }
    const wasOpen = drawerWasOpen;
    drawerWasOpen = open;
    queueMicrotask(() => {
      if (open) {
        document.querySelector<HTMLElement>('.rr-nav__item--active')?.focus();
      } else if (wasOpen) {
        document.querySelector<HTMLElement>('.rr-header__menu')?.focus();
      }
    });
  });

  onMount(() => {
    void store.loadRunners();
    stopHealthObservation = observeConnectionHealth(() => void store.loadConnectionHealth(true));
    window.addEventListener('popstate', store.restoreNavigation);
    window.addEventListener('hashchange', store.restoreNavigation);
    window.addEventListener('keydown', handleEscape);
    navigationMedia = window.matchMedia('(max-width: 900px)');
    updateNavigationMode(navigationMedia);
    navigationMedia.addEventListener('change', updateNavigationMode);
  });

  onCleanup(() => {
    window.removeEventListener('popstate', store.restoreNavigation);
    window.removeEventListener('hashchange', store.restoreNavigation);
    window.removeEventListener('keydown', handleEscape);
    navigationMedia?.removeEventListener('change', updateNavigationMode);
    stopHealthObservation?.();
    store.stopPlanObservation();
    store.stopActivityObservation();
  });

  return (
    <div class="rr-app" data-product={productAvailable() ? 'true' : 'false'} style={{ 'grid-template-columns': productAvailable() ? undefined : 'minmax(0, 1fr)' }}>
      <Show when={productAvailable()}>
      <Navigation
        store={store}
        open={navigationOpen()}
        mobile={narrowNavigation()}
        onClose={() => setNavigationOpen(false)}
        onAddWorkspace={addWorkspace}
      />
      </Show>
      <button
        class="rr-nav-scrim"
        classList={{ 'rr-nav-scrim--open': navigationOpen() && productAvailable() }}
        type="button"
        aria-label="Close navigation"
        aria-hidden={navigationOpen() && productAvailable() ? undefined : 'true'}
        tabindex={-1}
        onClick={() => setNavigationOpen(false)}
      />
      <div class="rr-shell" inert={navigationOpen() && narrowNavigation()}>
        <Show when={productAvailable()}>
          <Header store={store} onMenu={() => setNavigationOpen(true)} onAddWorkspace={addWorkspace} />
        </Show>
        <main class="rr-main" id="main-content">
          <Notifications store={store} />
          <ManagePage store={store} />
          <Show when={store.state.credentialsOpen}>
            <dialog class="rr-credentials-dialog" aria-label="Owner credentials" ref={dialog => queueMicrotask(() => dialog.showModal())}
              onCancel={event => { event.preventDefault(); store.closeCredentials(); }}>
              <Button onClick={() => store.closeCredentials()}>Close owner credentials</Button>
              <CredentialCenterPanel store={store} />
            </dialog>
          </Show>
        </main>
      </div>
      <OperationalStatus store={store} inert={navigationOpen() && narrowNavigation()} />
    </div>
  );
}
