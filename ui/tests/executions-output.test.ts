import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

test('run output API preserves the incremental cursor and supports cancellation', () => {
  const api = readFileSync('ui/src/api/execution.ts', 'utf8');
  assert.match(api, /job: jobId/);
  assert.match(api, /offset: String\(offset\)/);
  assert.match(api, /max_bytes: String\(maxBytes\)/);
  assert.match(api, /signal\?: AbortSignal/);
  assert.match(api, /cache: 'no-store',\s*signal,/);
  assert.match(api, /job_state: string/);
});

test('Runs output is a live modal and no longer uses global inline output state', () => {
  const panel = readFileSync('ui/src/features/executions/ExecutionsPanel.tsx', 'utf8');

  assert.match(panel, /<Dialog title=/);
  assert.match(panel, /readRunOutput\(runner, project, jobId, offset/);
  assert.match(panel, /snapshot\.offset !== offset/);
  assert.match(panel, /setTimeout\(\(\) => void refreshOutput/);
  assert.match(panel, /requestAbort\?\.abort\(\)/);
  assert.match(panel, /host\.log/);
  assert.doesNotMatch(panel, /state\.executionOutput|loadExecutionOutput/);
});

