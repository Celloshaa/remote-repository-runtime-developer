import {For,Show,createEffect,createSignal,onCleanup} from 'solid-js';
import type {AppStore} from '../../app/store';
import {Panel} from '../../design/composites/Panel';

interface Preview {public_url:string;title:string;job:string}

export function PreviewPanel(props:{store:AppStore;project:string}) {
  const [previews,setPreviews]=createSignal<Preview[]>([]);
  const [error,setError]=createSignal<string|null>(null);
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
        if(!response.ok)throw new Error('App previews could not be loaded.');
        const value=await response.json() as {previews?:unknown};
        if(!Array.isArray(value.previews))throw new Error('Invalid app preview response.');
        const safe=value.previews.filter((p):p is Preview=>{
          if(!p||typeof p!=='object'||typeof p.public_url!=='string'||typeof p.title!=='string'||typeof p.job!=='string')return false;
          try {const url=new URL(p.public_url);return url.protocol==='https:'&&url.hostname.endsWith(`.${window.location.hostname}`)&&/^p-[a-f0-9]{32}$/.test(url.hostname.slice(0,-window.location.hostname.length-1))&&!url.port&&!url.username&&!url.password;}catch{return false;}
        });
        if(current===generation)setPreviews(safe);
      }catch(e){if(!controller.signal.aborted&&current===generation)setError(e instanceof Error?e.message:'App previews unavailable.');}
    })();
  });
  return <Show when={previews().length>0||error()}><Panel title="App previews" hint="Open the running app in an isolated, authenticated preview.">
    <Show when={error()}>{message=><p role="status">{message()}</p>}</Show>
    <For each={previews()}>{preview=><p><a href={preview.public_url} target="_blank" rel="noopener noreferrer">Open {preview.title}</a></p>}</For>
  </Panel></Show>;
}
