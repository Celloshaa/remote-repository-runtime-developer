import { For, Show, createEffect, createSignal, createUniqueId, onMount, onCleanup, untrack } from 'solid-js';
import type { JSX } from 'solid-js';
import type { AppStore } from '../../app/store';
import { ownerCredentials, type OwnerCredential, type CredentialMutation } from '../../api/credentials';
import { Panel } from '../../design/composites/Panel';
import { Button } from '../../design/primitives/Button';
import { TextInput } from '../../design/primitives/TextInput';
import { WorkersAiPanel } from './WorkersAiPanel';

function TokenField(props:{label:string;value:string;onValue:(value:string)=>void;disabled:boolean}):JSX.Element {
  const id=createUniqueId();
  const size=(element:HTMLTextAreaElement):void=>{element.style.height='auto';element.style.height=`${element.scrollHeight}px`;};
  let field:HTMLTextAreaElement|undefined;
  onMount(()=>{
    if(!field)return;
    const element=field;let width=-1;
    const observer=new ResizeObserver(entries=>{
      const next=entries[0]?.contentRect.width;
      if(next===undefined||next===width)return;
      width=next;size(element);
    });
    observer.observe(element);size(element);
    onCleanup(()=>observer.disconnect());
  });
  return <div class="rr-field"><label class="rr-field__label" for={id}>{props.label}</label>
    <textarea id={id} class="rr-input" dir="ltr" wrap="soft" rows={2} autocomplete="off" spellcheck={false}
      style={{resize:'vertical','white-space':'pre-wrap','overflow-wrap':'anywhere'}}
      ref={element=>{field=element;}} value={props.value} disabled={props.disabled}
      onInput={event=>{props.onValue(event.currentTarget.value);size(event.currentTarget);}}/>
  </div>;
}

/** The single authenticated owner token editor, shared by Desktop and Online. */
export function CredentialCenterPanel(props:{store:AppStore}):JSX.Element {
  const [entries,setEntries]=createSignal<OwnerCredential[]>([]);
  const [busy,setBusy]=createSignal(false);
  const [error,setError]=createSignal('');
  const [notice,setNotice]=createSignal('');
  const [label,setLabel]=createSignal('');
  const [provider,setProvider]=createSignal('cloudflare');
  const [value,setValue]=createSignal('');
  const [newId,setNewId]=createSignal(`owner.${crypto.randomUUID()}`);
  const [legacyDirectory,setLegacyDirectory]=createSignal('');
  let generation=0;
  const request=async(mutation?:CredentialMutation):Promise<void>=>{
    const runner=props.store.state.selectedRunner;if(!runner||busy())return;
    const current=++generation;setBusy(true);setError('');setNotice('');
    try {
      const result=await ownerCredentials(runner,mutation);
      if(current!==generation)return;
      setEntries(result.entries);
      if(mutation){props.store.credentialsChanged();setNotice(mutation.action==='import_legacy'?'Legacy credentials imported; source retained.':'Credential saved.');await Promise.all([props.store.listProjects(),props.store.loadOnboarding()]);if(mutation.action==='save'&&mutation.id.startsWith('remote.'))await props.store.loadConnectionHealth(true);}
    } catch(cause){if(current===generation)setError(cause instanceof Error?cause.message:'Credential operation failed.');}
    finally{if(current===generation)setBusy(false);}
  };
  createEffect(()=>{
    const runner=props.store.state.selectedRunner;++generation;setEntries([]);setError('');setNotice('');setBusy(false);
    if(runner)untrack(()=>void request());
  });
  const save=(entry:OwnerCredential)=>request({action:'save',...entry});
  const copy=async(entry:OwnerCredential):Promise<void>=>{
    try{await navigator.clipboard.writeText(entry.value);setNotice(`${entry.label} copied.`);}catch{setError('Clipboard unavailable. Select and copy the visible value.');}
  };
  const add=async():Promise<void>=>{
    if(!label().trim()||!value().trim())return;
    await save({id:newId(),provider:provider(),label:label().trim(),value:value()});
    if(!error()){setLabel('');setValue('');setNewId(`owner.${crypto.randomUUID()}`);}
  };
  return <div class="rr-stack">
    <Panel title="Owner credentials" hint="Stored tokens are visible in full to you here. Values stay in the protected Runner credential store and are never sent to model tools or Activity."
      actions={<Button disabled={busy()} onClick={()=>void request()}>Refresh credentials</Button>}>
      <div class="rr-stack">
        <For each={entries()}>{entry=>{
          const [draft,setDraft]=createSignal(entry.value);
          const current=()=>({...entry,value:draft()});
          return <section class="rr-settings-card rr-stack">
            <TokenField label={entry.label} value={draft()} onValue={setDraft} disabled={busy()}/>
            <div class="rr-item__actions">
              <Button disabled={busy()||!draft()} onClick={()=>void copy(current())}>Copy</Button>
              <Button disabled={busy()||!draft().trim()} onClick={()=>void save(current())}>{entry.id==='github.owner'?'Validate & save':'Save token'}</Button>
            </div>
          </section>;
        }}</For>
        <details class="rr-disclosure"><summary>Add an integration token</summary><div class="rr-stack rr-disclosure__body">
          <TextInput label="Integration" value={provider()} onValue={setProvider} disabled={busy()} placeholder="cloudflare"/>
          <TextInput label="Token name" value={label()} onValue={setLabel} disabled={busy()}/>
          <TokenField label="New integration token" value={value()} onValue={setValue} disabled={busy()}/>
          <Button disabled={busy()||!label().trim()||!provider().trim()||!value().trim()} onClick={()=>void add()}>Save integration token</Button>
        </div></details>
        <details class="rr-disclosure"><summary>Import legacy credentials</summary><div class="rr-stack rr-disclosure__body">
          <p>Import from an existing Developer instance. The source is retained; conflicting target values require explicit resolution.</p>
          <TextInput label="Legacy instance directory" value={legacyDirectory()} onValue={setLegacyDirectory} disabled={busy()} direction="ltr"/>
          <Button disabled={busy()||!legacyDirectory().trim()} onClick={()=>void request({action:'import_legacy',directory:legacyDirectory().trim()})}>Import credentials</Button>
        </div></details>
        <Show when={notice()}>{message=><p role="status">{message()}</p>}</Show>
        <Show when={error()}>{message=><p role="alert">{message()}</p>}</Show>
      </div>
    </Panel>
    <WorkersAiPanel store={props.store} primaryConfigured={entries().some(entry=>entry.id==='workers_ai.primary'&&Boolean(entry.value))} backupConfigured={entries().some(entry=>entry.id==='workers_ai.backup'&&Boolean(entry.value))}/>
  </div>;
}
