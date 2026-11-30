import {For, Show, createEffect, createMemo, createSignal, onCleanup} from 'solid-js';
import type {AppStore} from '../../app/store';
import {managedPath} from '../../app/environment';
import {artifactContentUrl} from '../../api/artifacts';
import './guidance-preview.css';

interface Preview {id:string;kind:'browser'|'local_app';public_url:string;local_url:string;title:string;job:string;target_id?:string;state:'open'|'closed'}
interface Output {artifact_id:string;turn_id:string;conversation_id:string;created_at:number;label:string;uri:string;stale:boolean;source_turn_deleted:boolean;source_turn_title?:string;local_path?:string;local_url?:string;online_url?:string;content_available?:boolean}
interface OutputPage {items:Output[];has_more:boolean;next_cursor?:string}
type Section = 'tabs'|'hosts'|'artifacts';
export function outputKind(item: Pick<Output,'label'|'local_path'|'uri'>): 'images'|'documents'|'other' {
  const name = item.local_path || item.uri || item.label;
  if (/\.(png|jpe?g|webp|gif)(?:[?#].*)?$/i.test(name)) return 'images';
  return /\.(pdf|txt|md|markdown|json)(?:[?#].*)?$/i.test(name) ? 'documents' : 'other';
}
function safeLink(value: string | undefined): string | undefined {
  if (!value) return undefined;
  try { const url = new URL(value); return ['http:','https:'].includes(url.protocol) ? url.href : undefined; } catch { return undefined; }
}

function validPublicPreview(item:Preview):boolean {
  try {const url=new URL(item.public_url);return url.protocol==='https:'&&url.hostname===`p-${item.id}.${window.location.hostname}`&&!url.port&&!url.username&&!url.password;}catch{return false;}
}

export function PreviewPanel(props:{store:AppStore;project:string}) {
  const [previews,setPreviews]=createSignal<Preview[]>([]);
  const [outputs,setOutputs]=createSignal<Output[]>([]);
  const [cursor,setCursor]=createSignal<string>();
  const [section,setSection]=createSignal<Section>('tabs');
  const [filter,setFilter]=createSignal('all');
  const [search,setSearch]=createSignal('');
  const [error,setError]=createSignal<string|null>(null);
  const [changing,setChanging]=createSignal<string|null>(null);
  let generation=0;
  let identity='';

  const matches = (value:string) => value.toLocaleLowerCase().includes(search().trim().toLocaleLowerCase());
  const tabs=createMemo(()=>previews().filter(item=>item.kind==='browser'));
  const hosts=createMemo(()=>previews().filter(item=>item.kind==='local_app'));
  const visiblePreviews=createMemo(()=>(section()==='tabs'?tabs():hosts()).filter(item=>matches(`${item.title} ${item.local_url}`)));
  const visibleOutputs=createMemo(()=>outputs().filter(item=>matches(`${item.label} ${item.local_path ?? item.uri}`) && (filter()==='all'||outputKind(item)===filter())));
  async function readOutputs(machine:string,project:string,next?:string,signal?:AbortSignal):Promise<OutputPage> {
    const params=new URLSearchParams({project,scope:'repository',view:'artifacts'});
    if(next)params.set('cursor',next);
    const response=await fetch(`${managedPath(machine)}/history?${params}`,{credentials:'same-origin',cache:'no-store',signal});
    if(!response.ok)throw new Error('Outputs could not be loaded.');
    return response.json() as Promise<OutputPage>;
  }
  createEffect(()=>{
    const machine=props.store.state.selectedRunner;
    const project=props.project;
    props.store.state.liveRevision;
    const key=`${machine}\0${project}`;
    if(identity!==key){identity=key;setPreviews([]);setOutputs([]);setCursor(undefined);setError(null);}
    const current=++generation;
    const controller=new AbortController();onCleanup(()=>controller.abort());
    if(!machine)return;
    void (async()=>{
      try {
        const [response,page]=await Promise.all([
          fetch(`${managedPath(machine)}/previews?project=${encodeURIComponent(project)}`,{credentials:'same-origin',cache:'no-store',signal:controller.signal}),
          readOutputs(machine,project,undefined,controller.signal),
        ]);
        if(!response.ok && response.status!==409 && response.status!==404)throw new Error('Previews could not be loaded.');
        const value=response.ok?await response.json() as {previews?:Preview[]}:{previews:[]};
        if(current!==generation)return;
        const items=(value.previews??[]).filter(item=>/^[a-f0-9]{32}$/.test(item.id)&&['browser','local_app'].includes(item.kind)&&validPublicPreview(item));
        setPreviews(items);
        // Refresh loaded output pages too, so a removal/stale update cannot leave old cards behind.
        const all=[...page.items];let next=page.next_cursor;
        const loaded=outputs().length;
        while(next&&all.length<loaded){const older=await readOutputs(machine,project,next,controller.signal);all.push(...older.items);next=older.next_cursor;}
        if(current!==generation)return;
        setOutputs(all);setCursor(next);setError(null);
      }catch(cause){if(!controller.signal.aborted&&current===generation)setError(cause instanceof Error?cause.message:'Preview unavailable.');}
    })();
  });
  async function olderOutputs() {
    const machine=props.store.state.selectedRunner;const next=cursor();if(!machine||!next||changing())return;
    const current=generation;setChanging('older');setError(null);
    try {const page=await readOutputs(machine,props.project,next);if(current===generation){setOutputs(items=>[...items,...page.items]);setCursor(page.next_cursor);}}
    catch(cause){setError(cause instanceof Error?cause.message:'Older outputs unavailable.');}finally{setChanging(null);}
  }
  async function copy(value:string) {
    try {await navigator.clipboard.writeText(value);}catch{setError('Could not copy. Use More to select the URL or path.');}
  }
  async function setPreviewState(preview:Preview,open:boolean) {
    const machine=props.store.state.selectedRunner;if(!machine||changing())return;
    const current=generation;setChanging(preview.id);setError(null);
    try {
      const response=await fetch(`${managedPath(machine)}/previews/${preview.id}/${open?'open':'close'}`,{method:'POST',credentials:'same-origin'});
      if(response.status===404){if(current===generation)setPreviews(items=>items.filter(item=>item.id!==preview.id));throw new Error('Preview is no longer available.');}
      if(!response.ok)throw new Error(`Preview could not be ${open?'reopened':'closed'}.`);
      const value=await response.json() as {id:string;state:'open'|'closed'};
      if(value.id!==preview.id||!['open','closed'].includes(value.state))throw new Error('Invalid preview lifecycle response.');
      if(current===generation)setPreviews(items=>items.map(item=>item.id===preview.id?{...item,state:value.state}:item));
    }catch(cause){setError(cause instanceof Error?cause.message:'Preview action failed.');}finally{setChanging(null);}
  }
  async function remove(item:Output) {
    const machine=props.store.state.selectedRunner;
    if(!machine||changing()||!window.confirm('Remove this output from Developer?\n\nThe underlying file will not be deleted.'))return;
    setChanging(item.artifact_id);setError(null);
    try {
      const response=await fetch(`${managedPath(machine)}/artifacts`,{method:'PUT',credentials:'same-origin',headers:{'Content-Type':'application/json'},body:JSON.stringify({action:'remove',id:item.artifact_id})});
      if(!response.ok)throw new Error('Output could not be removed from Developer.');
      setOutputs(items=>items.filter(value=>value.artifact_id!==item.artifact_id));props.store.repositoryChanged();
    }catch(cause){setError(cause instanceof Error?cause.message:'Removal failed.');}finally{setChanging(null);}
  }
  const outputUrl=(item:Output)=>props.store.state.selectedRunner?artifactContentUrl(props.store.state.selectedRunner!,item.artifact_id):undefined;
  const previewName=(item:Preview)=>item.title?.trim()||safeLink(item.local_url)|| (item.kind==='browser'?'Browser preview':'Local app');
  return <section class="outputs-panel"><h2>Preview &amp; outputs</h2><p>Everything currently open, served or produced by this repository.</p>
    <input class="outputs-search" type="search" aria-label="Search previews and outputs" placeholder="Search previews and outputs…" value={search()} onInput={event=>setSearch(event.currentTarget.value)}/>
    <nav class="outputs-sections" aria-label="Preview sections"><For each={(['tabs','hosts','artifacts'] as const)}>{id=><button type="button" aria-pressed={section()===id} onClick={()=>setSection(id)}>{id==='tabs'?'Tabs':id==='hosts'?'Hosts':'Artifacts'} {id==='tabs'?tabs().length:id==='hosts'?hosts().length:outputs().length}{id==='artifacts'&&cursor()?'+':''}</button>}</For></nav>
    <Show when={error()}>{message=><p role="alert">{message()}</p>}</Show>
    <Show when={section()!=='artifacts'}>
      <Show when={visiblePreviews().length} fallback={<p>{search()?'No matching previews.':section()==='tabs'?'No browser previews are currently tracked.':'No local app previews are currently available.'}</p>}>
        <div class="output-list"><For each={visiblePreviews()}>{item=><article class="output-card"><h3>{previewName(item)}</h3><p>{item.kind==='browser'?'Browser':'Local app'} · {item.state==='open'?'Open':'Closed'}</p><p class="output-url">{item.local_url}</p>
          <div class="output-actions"><Show when={item.state==='open'}><a href={safeLink(item.public_url)} target="_blank" rel="noopener noreferrer">{item.kind==='browser'?'Open preview':'Open online'}</a><Show when={item.kind==='local_app'&&safeLink(item.local_url)}><a href={safeLink(item.local_url)} target="_blank" rel="noopener noreferrer">Open local</a></Show></Show>
          <button type="button" onClick={()=>void copy(item.public_url)}>{item.kind==='browser'?'Copy URL':'Copy online URL'}</button><Show when={item.kind==='local_app'}><button type="button" onClick={()=>void copy(item.local_url)}>Copy local URL</button></Show></div>
          <details><summary>More</summary><p class="output-url">{item.public_url}</p><dl><dt>Preview ID</dt><dd>{item.id}</dd><dt>{item.kind==='browser'?'Target ID':'Job ID'}</dt><dd>{item.target_id||item.job}</dd></dl></details>
          <button class="output-remove" type="button" disabled={changing()!==null} onClick={()=>void setPreviewState(item,item.state!=='open')}>{item.state==='open'?'Close preview':'Reopen preview'}</button>
        </article>}</For></div>
      </Show>
    </Show>
    <Show when={section()==='artifacts'}>
      <nav class="outputs-sections" aria-label="Output filters"><For each={['all','images','documents','other']}>{value=><button type="button" aria-pressed={filter()===value} onClick={()=>setFilter(value)}>{value[0].toUpperCase()+value.slice(1)}</button>}</For></nav>
      <Show when={visibleOutputs().length} fallback={<p>{search()||filter()!=='all'?'No matching outputs.':'No repository outputs have been registered yet.'}</p>}>
        <div class="output-list"><For each={visibleOutputs()}>{item=><article class="output-card"><h3>{item.label||item.local_path?.split('/').pop()||'Repository output'}</h3>
          <p>{outputKind(item)==='images'?'Image':item.label.split('.').pop()?.toUpperCase()||'File'} · {item.stale?'Stale':'Ready'}</p><p>{new Date(item.created_at*1000).toLocaleString()}</p>
          <Show when={outputKind(item)==='images'&&!item.stale&&item.content_available}><a href={outputUrl(item)} target="_blank" rel="noopener noreferrer"><img class="output-thumbnail" src={outputUrl(item)} loading="lazy" alt={item.label}/></a></Show>
          <p>{item.source_turn_deleted?'Source turn deleted':`Source: ${item.source_turn_title || 'Repository Turn'}`} · {item.local_path?'Local':''}{item.local_path&&item.online_url?' + ':''}{item.online_url?'Online':''}</p>
          <div class="output-actions"><Show when={!item.stale&&item.content_available}><a href={outputUrl(item)} target="_blank" rel="noopener noreferrer">Open</a></Show><button type="button" onClick={()=>void copy(safeLink(item.online_url)||outputUrl(item)||item.local_path||item.uri)}>Copy link</button><Show when={!item.source_turn_deleted}><button type="button" onClick={()=>void props.store.openRepositorySourceTurn(item.turn_id,item.conversation_id)}>Source turn</button></Show></div>
          <details><summary>More</summary><dl><dt>Artifact ID</dt><dd>{item.artifact_id}</dd><dt>Path</dt><dd>{item.local_path||item.uri}</dd></dl><Show when={item.local_path}><button type="button" onClick={()=>void copy(item.local_path!)}>Copy path</button></Show><Show when={safeLink(item.online_url)}><a href={safeLink(item.online_url)} target="_blank" rel="noopener noreferrer">Open online</a></Show></details>
          <button class="output-remove" type="button" disabled={changing()!==null} onClick={()=>void remove(item)}>Remove from Developer</button>
        </article>}</For></div>
      </Show>
      <Show when={cursor()}><button type="button" disabled={changing()!==null} onClick={()=>void olderOutputs()}>Older outputs</button></Show>
    </Show>
  </section>;
}
