import {For, Show, createEffect, createMemo, createSignal, onCleanup} from 'solid-js';
import type {AppStore} from '../../app/store';
import {managedPath} from '../../app/environment';
import {artifactContentUrl} from '../../api/artifacts';
import {closeBrowserTab, readPreviews, setPreviewOpen, type Preview} from '../../api/previews';
import './guidance-preview.css';
interface Output {artifact_id:string;turn_id:string;conversation_id:string;created_at:number;label:string;uri:string;stale:boolean;source_turn_deleted:boolean;source_turn_title?:string;local_path?:string;local_url?:string;online_url?:string;content_available?:boolean}
interface OutputPage {items:Output[];has_more:boolean;next_cursor?:string}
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
  const [filter,setFilter]=createSignal('all');
  const [search,setSearch]=createSignal('');
  const [error,setError]=createSignal<string|null>(null);
  const [changing,setChanging]=createSignal<string|null>(null);
  const [copied,setCopied]=createSignal('');
  let generation=0;
  let identity='';

  const matches = (value:string) => value.toLocaleLowerCase().includes(search().trim().toLocaleLowerCase());
  const tabs=createMemo(()=>previews().filter(item=>item.kind==='browser'));
  const hosts=createMemo(()=>previews().filter(item=>item.kind==='local_app'));
  const visiblePreviews=(items:Preview[])=>items.filter(item=>matches(`${item.title} ${item.local_url} ${item.public_url}`));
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
        const [previewItems,page]=await Promise.all([
          readPreviews(machine,project,controller.signal),
          readOutputs(machine,project,undefined,controller.signal),
        ]);
        if(current!==generation)return;
        const items=previewItems.filter(item=>/^[a-f0-9]{32}$/.test(item.id)&&['browser','local_app'].includes(item.kind)&&validPublicPreview(item));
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
    try {await navigator.clipboard.writeText(value);setCopied(value);setError(null);}
    catch{setError('Could not copy. Select the URL or path and copy it manually.');}
  }
  async function setPreviewState(preview:Preview,open:boolean) {
    const machine=props.store.state.selectedRunner;if(!machine||changing())return;
    const key=identity;setChanging(preview.id);setError(null);
    try {
      const value=await setPreviewOpen(machine,preview.id,open);
      if(value.id!==preview.id||!['open','closed'].includes(value.state))throw new Error('Invalid preview lifecycle response.');
      if(key===identity)setPreviews(items=>items.map(item=>item.id===preview.id?{...item,state:value.state}:item));
      if(key===identity)props.store.repositoryChanged();
    }catch(cause){
      if(cause instanceof Error&&cause.message==='Preview is no longer available.'&&key===identity)setPreviews(items=>items.filter(item=>item.id!==preview.id));
      setError(cause instanceof Error?cause.message:'Preview action failed.');
    }finally{setChanging(null);}
  }
  async function closeTab(preview:Preview) {
    const machine=props.store.state.selectedRunner;if(!machine||changing()||preview.kind!=='browser')return;
    const key=identity;setChanging(preview.id);setError(null);
    try {
      await closeBrowserTab(machine,preview.id);
      if(key===identity){setPreviews(items=>items.filter(item=>item.id!==preview.id));props.store.repositoryChanged();}
    }catch(cause){
      if(cause instanceof Error&&cause.message==='Browser tab is no longer available.'&&key===identity)setPreviews(items=>items.filter(item=>item.id!==preview.id));
      setError(cause instanceof Error?cause.message:'Browser tab could not be closed.');
    }finally{setChanging(null);}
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
  const copyLabel=(value:string,label:string)=>copied()===value?'Copied':label;
  const previewRows=(items:Preview[],empty:string)=><Show when={items.length} fallback={<p class="output-empty">{search().trim()?'No matching previews.':empty}</p>}>
    <div class="output-list"><For each={items}>{item=>{
      const online=()=>item.state==='open'?safeLink(item.public_url):undefined;
      const local=()=>item.kind==='local_app'&&item.state==='open'?safeLink(item.local_url):undefined;
      return <article class="output-card">
        <div class="output-info">
          <div class="output-title">
            <h4><Show when={online()} fallback={previewName(item)}>{url=>
              <a href={url()} target="_blank" rel="noopener noreferrer">{previewName(item)}</a>
            }</Show></h4>
            <span class="output-state" data-available={item.state==='open'}>{item.state==='open'?'Open':'Closed'}</span>
          </div>
          <p class="output-url">{item.local_url}</p>
          <Show when={item.kind==='local_app'}><p class="output-url">{item.public_url}</p></Show>
        </div>
        <div class="output-actions">
          <Show when={online()}>{url=><a class="output-action output-primary" href={url()} target="_blank" rel="noopener noreferrer">{item.kind==='browser'?'Open preview':'Open online'}</a>}</Show>
          <Show when={local()}>{url=><a class="output-action" href={url()} target="_blank" rel="noopener noreferrer">Open local</a>}</Show>
          <button class="output-action" type="button" onClick={()=>void copy(item.public_url)}>{copyLabel(item.public_url,item.kind==='browser'?'Copy URL':'Copy online URL')}</button>
          <Show when={item.kind==='local_app'&&item.local_url}>
            <button class="output-action" type="button" onClick={()=>void copy(item.local_url)}>{copyLabel(item.local_url,'Copy local URL')}</button>
          </Show>
          <Show when={item.kind==='browser'} fallback={
            <button class="output-action" classList={{'output-primary':item.state==='closed'}} type="button" disabled={changing()!==null} onClick={()=>void setPreviewState(item,item.state==='closed')}>
              {item.state==='open'?'Close preview':'Reopen preview'}
            </button>
          }>
            <Show when={item.state==='closed'}>
              <button class="output-action" type="button" disabled={changing()!==null} onClick={()=>void setPreviewState(item,true)}>Reopen preview</button>
            </Show>
            <button class="output-action output-remove" type="button" disabled={changing()!==null} onClick={()=>void closeTab(item)}>Close tab</button>
          </Show>
        </div>
      </article>;
    }}</For></div>
  </Show>;

  return <section class="outputs-panel">
    <header class="outputs-header">
      <h2>Preview &amp; outputs</h2>
      <input class="outputs-search" type="search" aria-label="Search previews and outputs" placeholder="Search previews and outputs…" value={search()} onInput={event=>setSearch(event.currentTarget.value)}/>
    </header>
    <Show when={error()}>{message=><p role="alert" class="output-error">{message()}</p>}</Show>
    <section class="output-section" aria-labelledby="preview-tabs-heading">
      <h3 id="preview-tabs-heading">Browser tabs <span>{tabs().length}</span></h3>
      {previewRows(visiblePreviews(tabs()),'No browser previews are currently tracked.')}
    </section>
    <section class="output-section" aria-labelledby="preview-hosts-heading">
      <h3 id="preview-hosts-heading">Local hosts <span>{hosts().length}</span></h3>
      {previewRows(visiblePreviews(hosts()),'No local app previews are currently available.')}
    </section>
    <section class="output-section" aria-labelledby="preview-artifacts-heading">
      <div class="output-section-heading">
        <h3 id="preview-artifacts-heading">Artifacts <span>{outputs().length}{cursor()?'+':''}</span></h3>
        <Show when={outputs().length}>
          <select aria-label="Artifact type" value={filter()} onChange={event=>setFilter(event.currentTarget.value)}>
            <option value="all">All types</option><option value="images">Images</option>
            <option value="documents">Documents</option><option value="other">Other</option>
          </select>
        </Show>
      </div>
      <Show when={visibleOutputs().length} fallback={<p class="output-empty">{search().trim()||filter()!=='all'?'No matching outputs.':'No repository outputs have been registered yet.'}</p>}>
        <div class="output-list"><For each={visibleOutputs()}>{item=>{
          const name=item.label?.trim()||item.local_path?.split('/').pop()||'Repository output';
          const openUrl=()=>!item.stale&&item.content_available?outputUrl(item):undefined;
          const onlineUrl=safeLink(item.online_url);
          const path=item.local_path||item.uri;
          const copyValue=onlineUrl||openUrl()||path;
          const type=outputKind(item)==='images'?'Image':name.match(/\.([^.]+)$/)?.[1].toUpperCase()||'File';
          return <article class="output-card">
            <div class="output-info output-file">
              <Show when={outputKind(item)==='images'&&openUrl()}>{url=>
                <a href={url()} target="_blank" rel="noopener noreferrer"><img class="output-thumbnail" src={url()} loading="lazy" alt={name}/></a>
              }</Show>
              <div>
                <div class="output-title">
                  <h4><Show when={openUrl()||onlineUrl} fallback={name}>{url=><a href={url()} target="_blank" rel="noopener noreferrer">{name}</a>}</Show></h4>
                  <span class="output-state" data-available={!item.stale}>{item.stale?'Stale':'Ready'}</span>
                </div>
                <p>{type} · {new Date(item.created_at*1000).toLocaleString()}</p>
                <p>{item.source_turn_deleted?'Source turn deleted':item.source_turn_title||'Repository Turn'}</p>
              </div>
            </div>
            <div class="output-actions">
              <Show when={openUrl()}>{url=><a class="output-action output-primary" href={url()} target="_blank" rel="noopener noreferrer">Open</a>}</Show>
              <Show when={onlineUrl}><a class="output-action" href={onlineUrl} target="_blank" rel="noopener noreferrer">Open online</a></Show>
              <Show when={copyValue}><button class="output-action" type="button" onClick={()=>void copy(copyValue)}>{copyLabel(copyValue,onlineUrl||openUrl()?'Copy link':'Copy path')}</button></Show>
              <Show when={!item.source_turn_deleted}><button class="output-action" type="button" onClick={()=>void props.store.openRepositorySourceTurn(item.turn_id,item.conversation_id)}>Source turn</button></Show>
              <button class="output-action output-remove" type="button" disabled={changing()!==null} onClick={()=>void remove(item)}>Remove from Developer</button>
            </div>
          </article>;
        }}</For></div>
      </Show>
      <Show when={cursor()}><button class="output-action output-older" type="button" disabled={changing()!==null} onClick={()=>void olderOutputs()}>Older outputs</button></Show>
    </section>
  </section>;
}
