import { Show } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { Panel } from '../../design/composites/Panel';
import { Badge } from '../../design/primitives/Badge';
import { Button } from '../../design/primitives/Button';

export function GitHubTokenPanel(props: { store: AppStore }): JSX.Element {
  const configured = (): boolean => (
    props.store.state.onboarding?.requirements.github_credential_ready
    ?? props.store.state.githubCredentialConfigured
  );

  return (
    <Panel
      title="GitHub access"
      hint="GitHub credentials are managed only in Owner credentials. This surface never reads or edits token values."
      actions={(
        <Button variant="primary" onClick={() => props.store.openCredentials()}>
          Manage owner credentials
        </Button>
      )}
    >
      <div class="rr-stack">
        <Show
          when={configured()}
          fallback={<p class="rr-empty">No validated GitHub credential is configured for this Runner.</p>}
        >
          <div class="rr-row">
            <Badge tone="ok">Credential configured</Badge>
            <span class="rr-item__detail">The validated credential is stored in the Runner Vault.</span>
          </div>
        </Show>
        <p class="rr-item__detail">
          Add, replace, validate, reveal, or copy the GitHub token only through Owner credentials.
          After a save, onboarding and repository access refresh from that same credential authority.
        </p>
      </div>
    </Panel>
  );
}
