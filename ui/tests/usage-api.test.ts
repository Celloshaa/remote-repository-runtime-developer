import assert from 'node:assert/strict';
import test from 'node:test';
import { usageSnapshot } from '../src/api/usage.ts';

test('usage reads the existing owner telemetry route and preserves unavailable provider values', async () => {
  const original = globalThis.fetch;
  const body = {credentials:[{roles:['workers_ai_primary'],workers_ai:null,api_quota:{status:'unavailable',value:null,reason:'provider_unreachable'}}]};
  globalThis.fetch = async (path, options) => {
    assert.equal(path,'/r/fixture/usage');
    assert.equal(options?.credentials,'same-origin');
    assert.equal(options?.cache,'no-store');
    assert.equal(options?.body,undefined);
    assert.equal(options?.headers,undefined);
    return Response.json(body);
  };
  try { assert.deepEqual(await usageSnapshot('fixture'),body); }
  finally { globalThis.fetch=original; }
});
test('usage API errors cannot become fabricated successful metrics', async () => {
  const original=globalThis.fetch;
  globalThis.fetch=async()=>Response.json({error:'Provider usage unavailable'},{status:503});
  try { await assert.rejects(usageSnapshot('fixture'),/Provider usage unavailable/); }
  finally { globalThis.fetch=original; }
});
