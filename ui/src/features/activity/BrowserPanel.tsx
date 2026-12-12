import {For, Show, createEffect, createMemo, createSignal, onCleanup} from 'solid-js';
import type {AppStore} from '../../app/store';
import {closeBrowserTab, readPreviews, setPreviewOpen, type Preview} from '../../api/previews';
import './guidance-preview.css';

function safeLink(value: string | undefined): string | undefined {
  if (!value) return undefined;
  try { const url = new URL(value); return ['http:','https:'].includes(url.protocol) ? url.href : undefined; } catch { return undefined; }
}

export function BrowserPanel(props:{store:AppStore}) {
  const [tabs,setTabs]=createSignal<Preview[]>([]);
  const [error,setError]=createSignal<string|null>(null);
  const [changing,setChanging]=createSignal<string|null>(null);
  const closeButtons=new Map<string,HTMLButtonElement>();
  let heading:HTMLHeadingElement|undefined;
  let generation=0;

  createEffect(()=>{
    const runner=props.store.state.selectedRunner;
    props.store.state.liveRevision;
    const current=++generation;
    const controller=new AbortController();onCleanup(()=>controller.abort());
    if(!runner){setTabs([]);return;}
    void readPreviews(runner,undefined,controller.signal).then(items=>{
      if(current!==generation)return;
      setTabs(items.filter(item=>item.kind==='browser'&&/^[a-f0-9]{32}$/.test(item.id)));
      setError(null);
    }).catch(cause=>{if(!controller.signal.aborted&&current===generation)setError(cause instanceof Error?cause.message:'Browser tabs are unavailable.');});
  });

  const groups=createMemo(()=>{
    const grouped=new Map<string,{label:string;repository?:string;items:Preview[]}>();
    for(const tab of tabs()){
      const key=tab.repository||tab.project||'__unassigned__';
      const current:{label:string;repository?:string;items:Preview[]}=grouped.get(key)??{label:tab.project||tab.repository||'Unassigned',repository:tab.repository,items:[]};
      current.items.push(tab);grouped.set(key,current);
    }
    return [...grouped.values()].sort((a,b)=>a.label.localeCompare(b.label));
  });

  async function closeTab(tab:Preview){
    const runner=props.store.state.selectedRunner;if(!runner||changing())return;
    const ids=tabs().map(item=>item.id);const index=ids.indexOf(tab.id);const focusId=ids[index+1]??ids[index-1];
    setChanging(tab.id);setError(null);
    try{
      await closeBrowserTab(runner,tab.id);
      setTabs(items=>items.filter(item=>item.id!==tab.id));
      props.store.repositoryChanged();
      queueMicrotask(()=>{if(focusId)closeButtons.get(focusId)?.focus();else heading?.focus();});
    }catch(cause){
      if(cause instanceof Error&&cause.message==='Browser tab is no longer available.'){
        setTabs(items=>items.filter(item=>item.id!==tab.id));
        queueMicrotask(()=>{if(focusId)closeButtons.get(focusId)?.focus();else heading?.focus();});
      }else setError(cause instanceof Error?cause.message:'Browser tab could not be closed.');
    }finally{setChanging(null);}
  }

  async function openPreview(tab:Preview){
    const runner=props.store.state.selectedRunner;if(!runner||changing()||tab.state==='open')return;
    setChanging(tab.id);setError(null);
    try{
      await setPreviewOpen(runner,tab.id,true);
      setTabs(items=>items.map(item=>item.id===tab.id?{...item,state:'open'}:item));
      props.store.repositoryChanged();
    }catch(cause){
      setError(cause instanceof Error?cause.message:'Preview could not be opened.');
    }finally{setChanging(null);}
  }

  return <section class="outputs-panel" aria-labelledby="browser-tabs-heading">
    <header class="outputs-header"><div><h2 id="browser-tabs-heading" ref={heading} tabindex="-1">Browser tabs</h2><p>Developer-managed tabs across repositories.</p></div></header>
    <Show when={error()}>{message=><p role="alert" class="output-error">{message()}</p>}</Show>
    <Show when={groups().length} fallback={<p class="output-empty">No Developer-managed browser tabs are open.</p>}>
      <For each={groups()}>{group=><section class="output-section">
        <h3>{group.label} <span>{group.items.length}</span></h3>
        <Show when={group.repository}><p class="output-url">{group.repository}</p></Show>
        <div class="output-list"><For each={group.items}>{tab=>{
          const preview=()=>tab.state==='open'?safeLink(tab.public_url):undefined;
          return <article class="output-card">
            <div class="output-info"><div class="output-title"><h4><Show when={preview()} fallback={tab.title||'Developer Browser'}>{url=><a href={url()} target="_blank" rel="noopener noreferrer">{tab.title||'Developer Browser'}</a>}</Show></h4></div><p class="output-url">{tab.local_url}</p></div>
            <div class="output-actions">
              <Show when={tab.state==='closed'}>
                <button class="output-action output-primary" type="button" disabled={changing()!==null} onClick={()=>void openPreview(tab)}>{changing()===tab.id?'Opening…':'Preview'}</button>
              </Show>
              <button ref={element=>closeButtons.set(tab.id,element)} class="output-action output-remove" type="button" disabled={changing()!==null} onClick={()=>void closeTab(tab)}>{changing()===tab.id?'Closing…':'Close tab'}</button>
            </div>
          </article>;
        }}</For></div>
      </section>}</For>
    </Show>
  </section>;
}
