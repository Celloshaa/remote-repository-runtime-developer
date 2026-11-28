import {For,Show,createEffect,createSignal,onCleanup} from 'solid-js';
import type {AppStore} from '../../app/store';
import {Panel} from '../../design/composites/Panel';

interface Preview {id:string;public_url:string;title:string;job:string;state:'open'|'closed'}

export function PreviewPanel(props:{store:AppStore;project:string}) {
  const [previews,setPreviews]=createSignal<Preview[]>([]);
  const [error,setError]=createSignal<string|null>(null);
  const [changing,setChanging]=createSignal<string|null>(null);
  let generation=0;
  createEffect(()=>{
    const machine=props.store.state.selectedRunner;
    const project=props.project;
    props.store.state.liveRevision;
    const current=++generation;
    const controller=new AbortController();
    onCleanup(()=>controller.abort());
    setPreviews([]);setError(null);
    if(!machine)return;
    void (async()=>{
      try {
        const response=await fetch(`/r/${encodeURIComponent(machine)}/previews?project=${encodeURIComponent(project)}`,{cache:'no-store',signal:controller.signal});
        if(response.status===409||response.status===404)return;
        if(!response.ok)throw new Error('Previews could not be loaded.');
        const value=await response.json() as {previews?:unknown};
        if(!Array.isArray(value.previews))throw new Error('Invalid app preview response.');
        const safe=value.previews.filter((p):p is Preview=>{
          if(!p||typeof p!=='object'||typeof p.id!=='string'||typeof p.public_url!=='string'||typeof p.title!=='string'||typeof p.job!=='string'||(p.state!=='open'&&p.state!=='closed'))return false;
          if(!/^[a-f0-9]{32}$/.test(p.id))return false;
          try {const url=new URL(p.public_url);return url.protocol==='https:'&&url.hostname===`p-${p.id}.${window.location.hostname}`&&!url.port&&!url.username&&!url.password;}catch{return false;}
        });
        if(current===generation)setPreviews(safe);
      }catch(e){if(!controller.signal.aborted&&current===generation)setError(e instanceof Error?e.message:'Previews unavailable.');}
    })();
  });
  async function setPreviewState(preview:Preview,open:boolean) {
    const machine=props.store.state.selectedRunner;
    if(!machine||changing())return;
    setChanging(preview.id);setError(null);
    try {
      const action=open?'open':'close';
      const response=await fetch(`/r/${encodeURIComponent(machine)}/previews/${preview.id}/${action}`,{method:'POST'});
      if(response.status===404){setPreviews(current=>current.filter(item=>item.id!==preview.id));throw new Error('Preview is no longer available.');}
      if(!response.ok)throw new Error(`Preview could not be ${open?'reopened':'closed'}.`);
      const value=await response.json() as {id?:unknown;state?:unknown};
      if(value.id!==preview.id||(value.state!=='open'&&value.state!=='closed'))throw new Error('Invalid preview lifecycle response.');
      setPreviews(current=>current.map(item=>item.id===preview.id?{...item,state:value.state as 'open'|'closed'}:item));
    }catch(e){setError(e instanceof Error?e.message:'Preview lifecycle action failed.');}
    finally{setChanging(null);}
  }
  return <Show when={previews().length>0||error()}><Panel title="Previews" hint="Open, close, or reopen the same tracked app or Browser preview.">
    <Show when={error()}>{message=><p role="status">{message()}</p>}</Show>
    <For each={previews()}>{preview=><p>
      <Show when={preview.state==='open'} fallback={<><span>{preview.title} · Closed</span>{' '}<button type="button" disabled={changing()===preview.id} onClick={()=>void setPreviewState(preview,true)}>Reopen preview</button></>}>
        <a href={preview.public_url} target="_blank" rel="noopener noreferrer">Open {preview.title}</a>{' '}<span>· Open</span>{' '}<button type="button" disabled={changing()===preview.id} onClick={()=>void setPreviewState(preview,false)}>Close preview</button>
      </Show>
    </p>}</For>
  </Panel></Show>;
}
