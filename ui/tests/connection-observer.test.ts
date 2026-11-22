import assert from 'node:assert/strict';
import test from 'node:test';
import { observeConnectionHealth } from '../src/api/connectionObserver.ts';

test('refreshes recovery with bounded backoff and keeps observing after online', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let calls = 0;
  let ready = false;
  const stop = observeConnectionHealth(async () => { calls++; }, () => ready);
  const tick = async (ms: number) => { t.mock.timers.tick(ms); await Promise.resolve(); };
  await tick(2_000);
  assert.equal(calls, 1);
  await tick(3_999);
  assert.equal(calls, 1);
  await tick(1);
  assert.equal(calls, 2);
  for (const delay of [8_000, 16_000, 32_000, 60_000, 60_000]) await tick(delay);
  assert.equal(calls, 7);
  ready = true;
  await tick(60_000);
  assert.equal(calls, 8);
  await tick(59_999);
  assert.equal(calls, 8);
  await tick(1);
  assert.equal(calls, 9);
  stop();
  await tick(600_000);
  assert.equal(calls, 9);
});

test('slow probe never overlaps and closing during a probe prevents rescheduling', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let calls = 0;
  let resolve!: () => void;
  const stop = observeConnectionHealth(() => {
    calls++;
    return new Promise<void>(done => { resolve = done; });
  }, () => false);
  t.mock.timers.tick(2_000);
  t.mock.timers.tick(600_000);
  assert.equal(calls, 1);
  stop();
  resolve();
  await Promise.resolve();
  t.mock.timers.tick(600_000);
  assert.equal(calls, 1);
});
