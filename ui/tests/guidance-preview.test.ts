import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import test from 'node:test';

const source=(path:string)=>readFileSync(path,'utf8');

test('Live Guidance uses the same Turn data and one existing live observation as Console and Preview',()=>{
  const manage=source('ui/src/pages/ManagePage.tsx');
  const console=source('ui/src/features/activity/ConsolePanel.tsx');
  const observation=source('ui/src/features/activity/RepositoryObservation.tsx');
  const guidance=source('ui/src/features/activity/GuidancePanel.tsx');
  assert.match(manage,/id: 'preview'/);
  assert.doesNotMatch(manage,/id: 'guidance'/);
  assert.match(manage, /state\.view === 'preview'}><PreviewPanel/);
  assert.equal((manage.match(/<PreviewPanel /g)||[]).length,1);
  assert.equal((manage.match(/<RepositoryObservation /g)||[]).length,1);
  assert.match(console,/<For each=\{pageTurnIds\(\)\}>/);
  assert.match(console,/<Show when=\{open\(\)\}><GuidanceConversation/);
  assert.doesNotMatch(console,/if \(!turn \|\| turn\.status === 'active'\) return;\s*clearNewActivity\(turnId\);\s*setOpenTurns/);
  assert.match(guidance,/<Show when=\{props.active\}>\s*<form class="guidance-composer"/);
  assert.match(console,/Needs you \{guidanceNeedsOwnerInput\(\)\[turnId\]\}/);
  assert.match(guidance,/const guidanceMessageIds = \(\) => thread\(\)\.map\(message => message\.guidance_id\)/);
  assert.match(guidance,/<For each=\{guidanceMessageIds\(\)\}>/);
  assert.doesNotMatch(guidance,/<For each=\{thread\(\)\}>/);
  assert.match(guidance,/createMemo<GuidanceMessage>/);
  assert.match(guidance,/message\(\)\.direction === 'owner_to_model'/);
  assert.match(guidance,/reply_to:message\.guidance_id/);
  assert.match(guidance,/props.active \? 'Waiting for model'/);
  assert.match(guidance,/Not delivered before this Turn ended/);
  assert.match(guidance,/Turn ended without an owner reply/);
  assert.match(guidance,/aria-label="Reply to model request"/);
  assert.equal((guidance.match(/<p dir="auto">/g)||[]).length,4);
  assert.equal((guidance.match(/<textarea[^>]*dir="auto"/g)||[]).length,2);
  assert.match(observation,/observeRepositoryTurn/);
  assert.match(observation,/onClosed: \(\) =>/);
  assert.match(observation,/setRepositoryLiveConnection\('idle'\)/);
  assert.match(observation,/refreshRepositoryTurn/);
  const historyApi=source('ui/src/api/history.ts');
  assert.match(historyApi,/activity\.closed/);
  assert.match(historyApi,/source\.close\(\);[\s\S]*callbacks\.onClosed\(\)/);
  assert.doesNotMatch(console,/observeRepositoryTurn/);
  for(const component of [guidance,source('ui/src/features/activity/PreviewPanel.tsx')]){
    assert.match(component,/liveRevision/);
    assert.doesNotMatch(component,/new (?:EventSource|WebSocket)|setInterval/);
  }
});

test('Guidance composer defaults to Continue, supports multiline and keyboard send, and preserves failure input',()=>{
  const component=source('ui/src/features/activity/GuidancePanel.tsx');
  assert.match(component,/\[close, setClose\] = createSignal\(false\)/);
  assert.match(component,/Respond and continue normally/);
  assert.match(component,/Ask the model to close this Turn after responding/);
  assert.match(component,/event\.key === 'Enter' && \(event\.ctrlKey \|\| event\.metaKey\)/);
  assert.match(component,/sending\(\) \|\| !text\(\)\.trim\(\)/);
  assert.match(component,/await repositoryGuidance[\s\S]*setText\(''\); setClose\(false\)/);
  const failure=component.slice(component.indexOf('    } catch (cause)'),component.indexOf('  async function clear'));
  assert.doesNotMatch(failure,/setText|setClose/);
  assert.match(component,/Waiting for model/);
  assert.match(component,/message\(\)\.answer_text !== null/);
  assert.match(component,/props.store.state.liveRevision;[\s\S]*props.active;/);
});

test('Preview uses existing lifecycle and artifact inventory with non-destructive wording',()=>{
  const component=source('ui/src/features/activity/PreviewPanel.tsx');
  assert.match(component,/Preview &amp; outputs/);
  assert.deepEqual([...component.matchAll(/<section class="output-section" aria-labelledby="preview-(\w+)-heading"/g)].map(match=>match[1]),['tabs','hosts','artifacts']);
  assert.match(component,/kind==='browser'/);
  assert.match(component,/kind==='local_app'/);
  assert.match(component,/scope:'repository',view:'artifacts'/);
  assert.match(component,/artifactContentUrl/);
  assert.match(component,/<img class="output-thumbnail"/);
  assert.match(component,/Remove this output from Developer\?/);
  assert.match(component,/The underlying file will not be deleted/);
  assert.match(component,/action:'remove',id:item\.artifact_id/);
  assert.match(component,/Source turn deleted/);
  assert.match(component,/openRepositorySourceTurn\(item\.turn_id,item\.conversation_id\)/);
  const store=source('ui/src/app/store.ts');
  assert.match(store,/async function openRepositorySourceTurn/);
  assert.match(store,/conversationId, turnId, view: 'details'/);
  assert.match(component,/kind==='browser'&&item\.state==='open'/);
  assert.match(component,/setPreviewState\(item,false\)/);
  assert.match(component,/closeBrowserTab/);
  assert.match(component,/Close tab/);
  assert.doesNotMatch(component,/item\.kind==='browser'[\s\S]{0,300}setPreviewState\(item,true\)/);
  assert.doesNotMatch(component,/Delete file/);
  const browser=source('ui/src/features/activity/BrowserPanel.tsx');
  assert.match(browser,/readPreviews\(runner,undefined/);
  assert.match(browser,/Developer-managed tabs across repositories/);
  assert.match(browser,/grouped=new Map/);
  assert.match(browser,/setPreviewOpen\(runner,tab\.id,true\)/);
  assert.match(browser,/changing\(\)===tab\.id\?'Opening…':'Preview'/);
  assert.match(browser,/closeBrowserTab\(runner,tab\.id\)/);
  assert.match(browser,/queueMicrotask/);
  const css=source('ui/src/features/activity/guidance-preview.css');
  assert.match(css,/grid-template-columns:minmax\(0,1fr\)/);
  assert.match(css,/overflow-wrap:\s*anywhere/);
  assert.match(css,/min-height:\s*44px/);
  assert.match(css,/width:\s*100%/);
});

test('Review contract keeps optional Guidance answers and adds optional owner input requests to the same three review calls',()=>{
  const contract=JSON.parse(source('CONTRACT.json'));
  let count=0;
  function walk(value:any){
    if(!value||typeof value!=='object')return;
    if(value.review?.properties?.guidance_answers){
      count++;
      assert.equal(value.review.required.includes('guidance_answers'),false);
      assert.deepEqual(value.review.properties.guidance_answers.items.required,['guidance_id','answer']);
      assert.equal(value.review.required.includes('owner_input_requests'),false);
      assert.deepEqual(value.review.properties.owner_input_requests.items.required,['prompt']);
    }
    for(const child of Object.values(value))walk(child);
  }
  walk(contract);assert.equal(count,3);
});


test('selected Turn separates conversation, semantic progress, logs and details without a second live channel',()=>{
  const console=source('ui/src/features/activity/ConsolePanel.tsx');
  assert.match(console,/All Turns/);
  assert.match(console,/const selectedTurnId = \(\) => state\.historyTurn/);
  assert.doesNotMatch(console,/setOpenTurns|turn-disclosure/);
  assert.match(console,/class="turn-breadcrumb"/);
  assert.match(console,/class="turn-awareness"/);
  assert.match(console,/data-kind=\{item\.kind\}/);
  assert.match(console,/data-status=\{item\.status\}/);
  assert.match(console,/\['overview', 'conversation', 'logs', 'details'\]/);
  assert.match(console,/item.kind === 'review'/);
  assert.match(console,/item.kind !== 'review'/);
  assert.match(console,/repositoryLogItemDetail\(item.item_id\)/);
  assert.doesNotMatch(console,/new EventSource|new WebSocket/);
  const handoff=source('ui/src/features/activity/HandoffPanel.tsx');
  assert.match(handoff,/value\(\).continuity/);
  assert.match(handoff,/value\(\).onboarding/);
});


test('Console shows concurrent branch Turns and observes the selected active Turn',()=>{
  const console=source('ui/src/features/activity/ConsolePanel.tsx');
  assert.match(console,/active Turns · all branches/);
  assert.match(console,/metaString\(turn\.metadata, 'git_branch'\)/);
  assert.match(console,/metaString\(turn\(\)\.metadata, 'git_branch'\)/);
  assert.match(console,/const active = \(\) => turn\(\)\.status === 'active'/);
  assert.doesNotMatch(console,/turnId === opened\(\)\.turn_id/);
  const observation=source('ui/src/features/activity/RepositoryObservation.tsx');
  assert.match(observation,/item.turn_id === state.historyTurn/);
  assert.match(observation,/\?\? turns.find\(item => item.status === 'active'\)/);
});
