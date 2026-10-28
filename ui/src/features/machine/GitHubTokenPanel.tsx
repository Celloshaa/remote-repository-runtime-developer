import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { Panel } from '../../design/composites/Panel';
import { Button } from '../../design/primitives/Button';
export function GitHubTokenPanel(props:{store:AppStore}):JSX.Element {
  return <Panel title="GitHub access" hint="GitHub credentials are managed in Owner credentials. Repository catalog access uses the selected Runner's saved token.">
    <p>{props.store.state.githubCredentialConfigured?'GitHub credential configured.':'GitHub credential not configured.'}</p>
    <Button onClick={()=>props.store.openCredentials()}>Manage owner credentials</Button>
  </Panel>;
}
