import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { chromium } from 'playwright';

const scenario = process.env.DEVELOPER_BROWSER_SCENARIO || 'smoke';
assert.equal(scenario, 'smoke', `Unsupported hosted browser scenario: ${scenario}`);

const outputDirectory = path.resolve(
  process.env.DEVELOPER_BROWSER_OUTPUT || 'hosted-browser-artifact',
);
await mkdir(outputDirectory, { recursive: true });

const target =
  process.env.DEVELOPER_BROWSER_TARGET?.trim() ||
  'data:text/html,<title>Developer hosted browser fixture</title><main><h1>Developer hosted browser fixture</h1></main>';
const protocol = new URL(target).protocol;
assert.ok(
  ['http:', 'https:', 'data:'].includes(protocol),
  'Hosted browser target must use http, https, or data',
);

const browser = await chromium.launch({ headless: true });
const context = await browser.newContext();
const page = await context.newPage();
const consoleErrors = [];
const pageErrors = [];
const failedRequests = [];
const responses = [];

page.on('console', message => {
  if (message.type() === 'error') consoleErrors.push(message.text());
});
page.on('pageerror', error => pageErrors.push(error.message));
page.on('requestfailed', request => {
  failedRequests.push({
    url: request.url(),
    failure: request.failure()?.errorText ?? 'unknown',
  });
});
page.on('response', response => {
  if (responses.length < 100) {
    responses.push({ url: response.url(), status: response.status() });
  }
});

let error;
await context.tracing.start({ screenshots: true, snapshots: true, sources: true });
try {
  const response = await page.goto(target, { waitUntil: 'domcontentloaded', timeout: 45_000 });
  if (response) {
    assert.ok(response.status() < 500, `Target returned HTTP ${response.status()}`);
  }
  await page.screenshot({
    path: path.join(outputDirectory, 'screenshot.png'),
    fullPage: true,
  });
  const report = {
    schema: 1,
    scenario,
    requested_target: target,
    final_url: page.url(),
    title: await page.title(),
    console_errors: consoleErrors,
    page_errors: pageErrors,
    failed_requests: failedRequests,
    responses,
  };
  await writeFile(
    path.join(outputDirectory, 'report.json'),
    JSON.stringify(report, null, 2) + '\n',
    'utf8',
  );
  assert.deepEqual(pageErrors, [], 'Hosted browser page has uncaught JavaScript errors');
} catch (cause) {
  error = cause;
  const report = {
    schema: 1,
    scenario,
    requested_target: target,
    final_url: page.url(),
    error: cause instanceof Error ? cause.message : String(cause),
    console_errors: consoleErrors,
    page_errors: pageErrors,
    failed_requests: failedRequests,
    responses,
  };
  await writeFile(
    path.join(outputDirectory, 'report.json'),
    JSON.stringify(report, null, 2) + '\n',
    'utf8',
  );
} finally {
  await context.tracing.stop({ path: path.join(outputDirectory, 'trace.zip') });
  await browser.close();
}

if (error) throw error;
