import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { readRepositoryPolicy, saveRepositoryPolicy } from '../src/api/projects';

test('repository policy owner UI uses the existing projects file boundary', async () => {
  const original = globalThis.fetch;
  const calls: { url: string; body: Record<string, unknown> }[] = [];
  globalThis.fetch = async (input, init) => {
    const body = JSON.parse(String(init?.body)) as Record<string, unknown>;
    calls.push({ url: String(input), body });
    assert.equal(init?.method, 'POST');
    assert.equal(init?.credentials, 'same-origin');
    return new Response(JSON.stringify({ path: '.developer/PROJECT_POLICY.md', exists: 'content' in body,
      content: body.content ?? '', max_bytes: 8192 }), { status: 200 });
  };
  try {
    const absent = await readRepositoryPolicy('developer', 'Any repository');
    assert.equal(absent.exists, false);
    const created = await saveRepositoryPolicy('developer', 'Any repository', '# Owner policy');
    assert.equal(created.content, '# Owner policy');
    const edited = await saveRepositoryPolicy('developer', 'Any repository', '# Edited policy');
    assert.equal(edited.content, '# Edited policy');
    assert.equal(calls.length, 3);
    assert(calls.every(call => call.url.endsWith('/projects')));
    assert.deepEqual(calls.map(call => call.body), [
      { action: 'repository_policy', project: 'Any repository' },
      { action: 'repository_policy', project: 'Any repository', content: '# Owner policy' },
      { action: 'repository_policy', project: 'Any repository', content: '# Edited policy' },
    ]);
    globalThis.fetch = async () => new Response(JSON.stringify({ error: 'Repository Policy: cannot read UTF-8' }), { status: 400 });
    await assert.rejects(() => readRepositoryPolicy('developer', 'Any repository'), /cannot read UTF-8/);
  } finally { globalThis.fetch = original; }
});

test('policy editor is in repository management and drafts survive live status revisions', () => {
  const source = readFileSync('ui/src/features/repository/RepositoryManagementPanel.tsx', 'utf8');
  assert.match(source, /<h3>Repository Policy<\/h3>/);
  assert.match(source, /No repository policy is defined\./);
  assert.match(source, /Create Repository Policy/);
  assert.match(source, /<TextArea label="Policy \(Markdown\)"/);
  assert.match(source, /createEffect\(on\(\[runner, \(\) => props.project\]/);
  assert.match(source, /saveRepositoryPolicy\(selectedRunner, props.project, policyDraft\(\)\)/);
  assert.match(source, /Not committed or pushed/);
  assert(source.indexOf('<h3>Repository Policy') < source.indexOf('when={status()}'), 'status refresh must not unmount the editor');
  const save = source.slice(source.indexOf('const savePolicy'), source.indexOf('const load'));
  assert(!/writeProject|pushRegistered|switchRepository|handoffTool/.test(save));
  assert.match(save, /repositoryChanged\(\)/);
  assert.match(save, /setPolicyError/);
});
