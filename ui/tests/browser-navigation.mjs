// Read-only shared UI smoke test. Supply an existing Playwright installation and live UI URL:
// DEVELOPER_PLAYWRIGHT_MODULE, DEVELOPER_BASE_URL, and optionally
// DEVELOPER_BROWSER_EXECUTABLE and DEVELOPER_SCREENSHOT_DIR. No dependencies are installed.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';

const modulePath = process.env.DEVELOPER_PLAYWRIGHT_MODULE;
const baseUrl = process.env.DEVELOPER_BASE_URL;
assert.ok(modulePath && baseUrl, 'Set DEVELOPER_PLAYWRIGHT_MODULE and DEVELOPER_BASE_URL');
const { chromium } = createRequire(import.meta.url)(modulePath);
const screenshotDirectory = process.env.DEVELOPER_SCREENSHOT_DIR;
if (screenshotDirectory) await mkdir(screenshotDirectory, { recursive: true });
const browser = await chromium.launch({
  headless: true,
  ...(process.env.DEVELOPER_BROWSER_EXECUTABLE ? { executablePath: process.env.DEVELOPER_BROWSER_EXECUTABLE } : {}),
});
try {
  const page = await browser.newPage({ viewport: { width: 1376, height: 736 } });
  const runtimeErrors = [], resourceErrors = [], requests = [];
  page.on('pageerror', error => runtimeErrors.push(error.message));
  page.on('console', message => {
    if (['error', 'warning'].includes(message.type())) resourceErrors.push(message.text());
  });
  page.on('response', response => {
    const route = new URL(response.url()).pathname;
    if (/^\/r\/[^/]+(?:\/|$)/.test(route)) requests.push({ route, status: response.status() });
  });
  const screenshot = async name => {
    if (screenshotDirectory) await page.screenshot({ path: path.join(screenshotDirectory, name) });
  };
  const destination = new URL(baseUrl);
  destination.hash = 'workspace?view=repositories';
  await page.goto(destination.href);
  assert.equal(await page.title(), 'Developer');
  await page.getByRole('heading', { name: 'Your repositories', exact: true }).waitFor();
  assert.ok(await page.getByRole('button', { name: 'Open repository', exact: true }).count(), 'live repositories render');
  await screenshot('repositories-1376x736.png');

  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByText('Current machine default', { exact: true }).waitFor();
  assert.equal(await page.evaluate(() => window.scrollY), 0, 'Settings starts at its heading');
  if (screenshotDirectory) await page.locator('.rr-execution-panel').screenshot({ path: path.join(screenshotDirectory, 'execution-settings.png') });
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  await page.getByRole('button', { name: 'Repositories', exact: true }).first().click();
  await page.getByRole('heading', { name: 'Your repositories', exact: true }).waitFor();
  assert.equal(await page.evaluate(() => window.scrollY), 0, 'changing pages resets document scroll');

  await page.getByRole('button', { name: 'Tools', exact: true }).click();
  await page.getByRole('heading', { name: 'MCP servers', exact: true }).waitFor();
  await page.getByRole('heading', { name: 'Skills', exact: true }).waitFor();
  const layouts = [];
  for (const viewport of [{ width: 1000, height: 700 }, { width: 1376, height: 736 }]) {
    await page.setViewportSize(viewport);
    await page.getByRole('button', { name: 'Help', exact: true }).click();
    await page.getByRole('heading', { name: 'Help & diagnostics', exact: true }).waitFor();
    const help = await page.getByRole('button', { name: 'Help', exact: true }).boundingBox();
    const status = await page.locator('.rr-operational-status').boundingBox();
    assert.ok(help && status && help.y + help.height <= status.y, 'Help remains clickable above the compact navigation status');
    layouts.push({ ...viewport, helpBottom: help.y + help.height, statusTop: status.y });
    await screenshot(`help-${viewport.width}x${viewport.height}.png`);
    await page.goBack();
    await page.getByRole('heading', { name: 'Skills', exact: true }).waitFor();
  }
  assert.deepEqual(runtimeErrors, [], 'navigation has no uncaught JavaScript errors');
  console.log(JSON.stringify({ title: await page.title(), layouts, requests, resourceErrors }));
} finally {
  await browser.close();
}
