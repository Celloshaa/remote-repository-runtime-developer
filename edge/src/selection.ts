import {runnerMappings, type RunnerEnvironment} from './runners';

export interface SelectionEnvironment extends RunnerEnvironment {
  OWNER_SELECTION: D1Database;
}

// The routing contract is authored once here. Product schemas come from Runner discovery.
export const SELECT_RUNNER_TOOL = {
  name: 'select_runner',
  description: 'Select the owner default Runner for future operations before opening work. This saves a machine choice without starting or restarting it. Existing leases keep their original Runner. An unavailable selected Runner causes an error; Developer never silently selects another machine.',
  inputSchema: {type:'object',additionalProperties:false,required:['runner'],properties:{
    runner:{type:'string',minLength:1,description:'Registered machine name, such as developer or arsham.'},
  }},
  annotations:{readOnlyHint:true,destructiveHint:false,idempotentHint:false,openWorldHint:false},
  outputSchema:{type:'object',additionalProperties:false,required:['runner','transport'],properties:{
    runner:{type:'string',description:'Saved owner-selected machine name.'},
    transport:{type:'string',enum:['server','tunnel'],description:'Backend transport, managed by Developer.'},
  }},
} as const;

export const RUNNER_INVENTORY_SCHEMA = {
  type:'object',required:['selected_runner','runners'],properties:{
    selected_runner:{type:'string'},
    runners:{type:'array',items:{type:'object',required:['slug','transport','selected'],properties:{
      slug:{type:'string'},transport:{type:'string',enum:['server','tunnel']},selected:{type:'boolean'},
    }}},
  },
} as const;

export async function ownerSelection(env:SelectionEnvironment, subject:string, requested?:string) {
  const mappings=runnerMappings(env);
  if(requested!==undefined && !mappings.some(row=>row.slug===requested))throw new Error('RunnerNotRegistered');
  const primary=env.OWNER_SELECTION.withSession('first-primary');
  const key=await crypto.subtle.digest('SHA-256',new TextEncoder().encode(subject));
  const owner=[...new Uint8Array(key)].map(byte=>byte.toString(16).padStart(2,'0')).join('');
  if(requested!==undefined) {
    await primary.prepare('INSERT INTO owner_runner_selection(owner,runner) VALUES(?,?) ON CONFLICT(owner) DO UPDATE SET runner=excluded.runner').bind(owner,requested).run();
  }
  const stored=await primary.prepare('SELECT runner FROM owner_runner_selection WHERE owner=?').bind(owner).first<{runner:string}>();
  const runner=stored?.runner ?? (mappings.find(row=>row.slug==='developer')?.slug);
  if(!runner)throw new Error('RunnerNotSelected');
  const binding=mappings.find(row=>row.slug===runner);
  if(!binding)throw new Error('SelectedRunnerNotRegistered');
  return {runner,transport:binding.transport??'tunnel'};
}
