// Development-only fixture: excluded from the authoritative owner build entry.
import { createSignal } from 'solid-js';
import { render } from 'solid-js/web';
import { ActivityView } from './src/features/activity/ActivityView';
import type { ActivityCheckpoint, ActivityConnection, ActivitySpan } from './src/features/activity/model';
import { Tabs } from './src/design/composites/Tabs';
import './src/design/tokens.css';
const epoch = Date.now()-60000;
const session = 'lease-current', prior = 'lease-previous';
const tasks = [{id:'8895b4f7-e751-4ee6-a118-52bd1d7f3dcd',name:'Activity rendered prototype gate',status:'in_progress'},{id:'facb7b3f-b0fc-4318-9596-25cdfa3ad637',name:'Professional UX and discovery harness',status:'completed'}];
const tabs=[{id:'overview',label:'Overview'},{id:'plan',label:'Plan / Shrimp'},{id:'activity',label:'Activity'},{id:'executions',label:'Executions'},{id:'learnings',label:'Learnings'}];
function Fixture() {
 const [repository,setRepository]=createSignal('/root/developer-20.3.6');
 const [selectedSession,setSession]=createSignal(session);
 const [connection,setConnection]=createSignal<ActivityConnection>('live');
 const [planFresh,setPlanFresh]=createSignal(true); const [live,setLive]=createSignal(true); const [ending,setEnding]=createSignal<{outcome:string;ended_at:number}|null>(null); const [jobs,setJobs]=createSignal<{job_id:string;started_at:number;state:'running'}[]>([]);
 const [filter,setFilter]=createSignal('');
 const [view,setView]=createSignal('activity');
 const [focus,setFocus]=createSignal('');
 const [spans,setSpans]=createSignal<ActivitySpan[]>([]);
 const [checkpoints,setCheckpoints]=createSignal<ActivityCheckpoint[]>([]);
 const make=(id:number,status:ActivitySpan['status']='success',tool='shell',task_id:string|null=tasks[0].id):ActivitySpan=>({span_id:`span-${id}`,session_id:session,trace_id:session,parent_span_id:null,sequence:id,repository:repository(),runner:'mcp-dev',lease:session,task_id,tool,action:null,summary:'بررسی نتیجه آزمون‌ها و تأیید شواهد پیاده‌سازی',started_at:epoch+id*1000,ended_at:status==='running'?null:epoch+id*1000+2800,status,detail:status==='failed'?'Tool failed. Raw provider error and payload were not persisted.':null});
 const standard=()=>[make(1,'success','gitnexus__impact',tasks[1].id),make(2,'success','load_skill',null),make(3,'failed','chrome-devtools__evaluate_script'),make(4,'cancelled'),make(5,'running','gitnexus__query'),make(6,'running','shell')];
 const url=(next:string,task='')=>{setView(next);setFocus(task);if(next==='activity')setFilter(task);history.pushState(null,'',`#workspace?repository=${encodeURIComponent(repository())}&view=${next}${task?'&task='+task:''}`)};
 window.addEventListener('popstate',()=>{const p=new URLSearchParams(location.hash.split('?')[1]);setView(p.get('view')??'activity');setFocus(p.get('task')??'');if(p.get('view')==='activity')setFilter(p.get('task')??'')});
 const fixture={
  mode(mode:string){setPlanFresh(mode !== 'stale-plan');setLive(true);setEnding(null);setJobs([]);setConnection('live');setSession(session);setFilter('');setView('activity');setCheckpoints([]);
   if(mode==='managed'){setJobs([{job_id:'fixture-job',started_at:epoch,state:'running'}]);setSpans([make(1)]);return;}
   if(mode==='finding'){const a=make(1,'success','lsp__get_diagnostics');const b=make(2,'running','lsp__get_references'); b.plan_progress={document:'current',exists:true,total:2,completed:1,active:1,remaining:1,blocked:0,percent:50,task:{...tasks[0],position:1}};setCheckpoints([{checkpoint_id:'checkpoint-1',session_id:session,sequence:3,repository:repository(),runner:'mcp-dev',lease:session,task_id:tasks[0].id,text:'Rust diagnostics passed; the remaining uncertainty is limited to TypeScript language provisioning.',created_at:epoch+3000}]);setSpans([a,b]);return;}
   if(['completed','completed_open','interrupted','released_unknown','cancelled-session','waiting','blocked'].includes(mode)){const a=make(1);if(mode==='waiting'||mode==='blocked'){setCheckpoints([{checkpoint_id:'checkpoint-1',session_id:session,sequence:2,repository:repository(),runner:'mcp-dev',lease:session,task_id:tasks[0].id,text:'Owner input is needed to resolve the remaining provider account question.',created_at:epoch+2000}]);}else{setLive(false);setConnection('history');setEnding({outcome:mode==='cancelled-session'?'cancelled':mode,ended_at:Date.now()});}setSpans([a]);return;}
   if(mode==='no-history'||mode==='idle'){setSpans([]);if(mode==='idle')setConnection('idle');return;}
   if(mode==='running'){setSpans([make(1,'running')]);return;}
   if(mode==='success'){setSpans([make(1),make(4)]);return;}
   if(mode==='failed'||mode==='cancelled'){setSpans([make(1,mode)]);return;}
   if(mode==='unassociated'){setSpans([make(1,'success','shell',null)]);return;}
   if(mode==='completed'){setSpans([make(1,'success','load_skill',tasks[1].id)]);return;}
   if(mode==='long'){const s=make(1,'failed','provider__'+ 'reconcile_hydrate_and_verify_repository_state_'.repeat(5));s.summary='بررسی پیاده‌سازی و شواهد معماری، حفظ قابلیت‌های ارائه‌دهنده و کنترل کیفیت رابط کاربر. '.repeat(8);setSpans([s]);return;}
   setSpans(standard());
   if(['disconnected','reconnecting'].includes(mode))setConnection(mode as ActivityConnection);
   if(mode==='history'){setLive(false);setSession(prior);setConnection('history');setSpans(standard().map(s=>({...s,session_id:prior,lease:prior,status:'success',ended_at:s.started_at+100})));}
   if(mode==='many')setSpans(Array.from({length:40},(_,i)=>make(i+1)));
  },
  append(){setSpans(old=>[...old,make(old.length+1,'success')])},
  repository(path:string){setRepository(path);setSpans([]);setCheckpoints([]);setSession(session);setFilter('');setView('activity')},
 };
 (window as unknown as {activityFixture:typeof fixture}).activityFixture=fixture;fixture.mode('parallel');
 return <><header class="rr-header"><h1 class="rr-header__title">{repository().split('/').pop()}</h1><span class="rr-header__meta">Developer · prototype fixture</span></header><main class="rr-main"><nav class="rr-tabs" aria-label="Developer global navigation"><button class="rr-button" onClick={()=>setView('repositories')}>Developer / Repositories</button><button class="rr-button" onClick={()=>setView('settings')}>Developer settings</button></nav><p class="rr-item__detail">{repository()} · Illustrative activity; not a live agent session</p><Tabs tabs={tabs} active={view()} onSelect={next=>url(next)}/><div role="tabpanel" id={`rr-panel-${view()}`} aria-labelledby={`rr-tab-${view()}`} tabindex="0">
 {view()==='activity'?<ActivityView repository={repository()} session={selectedSession()} sessions={spans().length || checkpoints().length?[{session_id:session,started_at:epoch},{session_id:prior,started_at:epoch-3600000}]:[]} spans={spans()} checkpoints={checkpoints()} tasks={tasks} planFresh={planFresh()} live={live()} ending={ending()} jobs={jobs()} connection={connection()} taskFilter={filter()} onSession={s=>{setSession(s);setConnection(s===session?'live':'history')}} onTaskFilter={setFilter} onPlan={task=>url('plan',task)} onExport={()=>{}} onDelete={()=>setSpans([])}/>:view()==='plan'?<section><h2>Plan / Shrimp</h2><h3>{tasks.find(t=>t.id===focus())?.name??'Select an exact task'}</h3><p>{focus()}</p><button class="rr-button" onClick={()=>url('activity',focus())}>View task activity</button></section>:<section><h2>{view()==='settings'?'Developer settings':view()}</h2><p>Global settings remain outside repository activity.</p><button class="rr-button" onClick={()=>url('activity')}>Return to repository activity</button></section>}
 </div></main></>;
}
render(()=> <Fixture/>,document.getElementById('root')!);
