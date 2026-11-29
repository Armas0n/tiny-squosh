import AxeBuilder from '@axe-core/playwright';
import type { APIRequestContext, Page } from '@playwright/test';
import { readFile, stat } from 'node:fs/promises';
import { test, expect, fixture } from './fixture';

async function chooseOption(page: Page, field: RegExp, option: string) {
  await page.getByRole('button', { name: field }).click();
  await page.getByRole('listbox').getByRole('option', { name: option, exact: true }).click();
}

test('JPEG batch stays offline, persists through refresh, and saves a complete deterministic ZIP', async ({
  page,
  app,
}) => {
  const external: string[] = [];
  const errors: string[] = [];
  page.on('request', (request) => {
    const url = new URL(request.url());
    if (['http:', 'https:'].includes(url.protocol) && !['127.0.0.1', 'localhost'].includes(url.hostname))
      external.push(url.origin);
  });
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto(app.url);
  await page
    .getByLabel('Image files')
    .setInputFiles([fixture('mountain.jpg'), fixture('still-life.jpg'), fixture('studio.jpg')]);
  await expect(page.locator('[data-state="ready"]')).toHaveCount(3);
  await page.reload();
  await expect(page.locator('[data-state="ready"]')).toHaveCount(3);
  const downloaded = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download all' }).click();
  const download = await downloaded;
  expect(download.suggestedFilename()).toBe('tinysquosh-3-images.zip');
  const path = await download.path();
  expect(path).not.toBeNull();
  const zip = await readFile(path!);
  expect(zip.readUInt32LE(0)).toBe(0x04034b50);
  for (const name of ['mountain-optimized.jpg', 'still-life-optimized.jpg', 'studio-optimized.jpg'])
    expect(zip.includes(Buffer.from(name))).toBe(true);
  const end = zip.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  expect(zip.readUInt16LE(end + 10)).toBe(3);
  const dialog = page.getByRole('dialog', { name: 'Export complete' });
  await expect(dialog).toContainText(download.suggestedFilename());
  await expect(dialog).not.toContainText('Your workspace is saved locally');
  await page.getByRole('button', { name: 'Back to workspace' }).click();
  expect(external).toEqual([]);
  expect(errors).toEqual([]);
});

test('unsupported and oversized sources fail independently while valid sources finish', async ({
  page,
  app,
}) => {
  await page.goto(app.url);
  await page.getByLabel('Image files').setInputFiles([
    { name: 'mountain.jpg', mimeType: 'image/jpeg', buffer: await readFile(fixture('mountain.jpg')) },
    { name: 'unsupported.txt', mimeType: 'text/plain', buffer: await readFile(fixture('unsupported.txt')) },
    { name: 'too-large.png', mimeType: 'image/png', buffer: Buffer.alloc(32 * 1024 * 1024 + 128) },
  ]);
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  await expect(page.locator('[data-state="failed"]')).toHaveCount(2);
  await expect(
    page.getByText('File exceeds the 32 MiB per-image limit.', { exact: true }).first(),
  ).toBeVisible();
  await expect(page.locator('[data-state="failed"]').filter({ hasText: 'unsupported.txt' })).toContainText(
    'Unsupported image',
  );
  const downloaded = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download all' }).click();
  await downloaded;
  await expect(page.getByRole('dialog')).toContainText('2 failed or unfinished files were left out');
});

test('inspector drafts change only the preview until settings are applied in one click', async ({
  page,
  app,
}) => {
  await page.goto(app.url);
  await page.getByLabel('Image files').setInputFiles([fixture('mountain.jpg'), fixture('still-life.jpg')]);
  await expect(page.locator('[data-state="ready"]')).toHaveCount(2);
  await page.getByRole('button', { name: 'Inspect mountain.jpg' }).click();
  await expect(page.getByRole('button', { name: /^Save optimized image/ })).toBeEnabled();
  const before = await page.getByTestId('preview-bytes').innerText();
  await chooseOption(page, /Output format/, 'WebP');
  await page.getByLabel('Quality', { exact: true }).focus();
  await page.keyboard.press('Home');
  await page.keyboard.press('ArrowRight');
  await expect(page.getByTestId('preview-bytes')).not.toHaveText(before);
  await expect(page.locator('[data-revision="1"]')).toHaveCount(2);
  await page.getByLabel('Select still-life.jpg', { exact: true }).uncheck();
  await page.getByLabel('Width', { exact: true }).fill('600');
  await chooseOption(page, /Metadata/, 'Keep metadata');
  await expect(page.getByRole('button', { name: /Metadata/ })).toContainText('Keep metadata');
  await expect(page.getByText('Keeps supported tags, including location when present.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Apply to selected image', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: 'Apply to selected image', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.locator('[data-state="ready"][data-revision="2"]')).toHaveCount(1);
  await expect(page.locator('[data-state="ready"][data-revision="1"]')).toHaveCount(1);
  await expect(page.getByRole('button', { name: /^Save optimized image/ })).toBeEnabled();
  await expect(page.locator('[data-revision="2"]')).toContainText('600 × 400');
  await expect(page.getByRole('button', { name: /Metadata/ })).toContainText('Keep metadata');
  await page.getByLabel('Before and after split').focus();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByLabel('Before and after split')).toHaveValue('51');
  await page.getByRole('button', { name: '100%', exact: true }).click();
  await expect(page.getByRole('button', { name: '100%', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
});

test('appearance preferences persist and stay usable at the largest font size', async ({ page, app }) => {
  await page.goto(app.url);
  await page.getByLabel('Image files').setInputFiles([fixture('mountain.jpg')]);
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  await page.getByRole('button', { name: 'Open settings' }).click();
  const theme = page.getByRole('button', { name: /Color theme/ });
  await theme.press('ArrowDown');
  await expect(page.getByRole('dialog', { name: 'Settings' }).getByRole('listbox')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('listbox')).toHaveCount(0);
  await expect(theme).toBeFocused();
  await chooseOption(page, /Color theme/, 'Dark');
  await page.getByLabel('App font size').fill('22');
  await page.getByRole('button', { name: 'Close settings' }).click();
  await page.reload();
  await expect(page.locator('body')).toHaveCSS('font-size', '22px');
  await expect(page.locator('html')).toHaveCSS('color-scheme', 'dark');
  for (const width of [320, 768, 1024, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
  }
  const dark = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa']).analyze();
  expect(dark.violations.filter((item) => ['serious', 'critical'].includes(item.impact ?? ''))).toEqual([]);
  await page.getByRole('button', { name: 'Open settings' }).click();
  await expect(theme).toContainText('Dark');
  await expect(page.getByLabel('App font size')).toHaveValue('22');
  await theme.press('Space');
  await page.keyboard.press('End');
  await page.keyboard.press('Enter');
  await expect(theme).toContainText('Warm');
  await page.getByLabel('App font size').fill('12');
  await expect(page.locator('body')).toHaveCSS('font-size', '12px');
  await expect(page.locator('html')).toHaveCSS('color-scheme', 'light');
});

test('full-screen preview compares the current draft and returns focus to the inspector', async ({
  page,
  app,
}) => {
  await page.goto(app.url);
  await page.getByLabel('Image files').setInputFiles([fixture('mountain.jpg')]);
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  await chooseOption(page, /Output format/, 'WebP');
  await expect(page.getByTestId('preview-bytes')).toContainText('WebP', { ignoreCase: true });
  const launch = page.getByRole('button', { name: 'Full-screen preview' });
  await launch.click();
  const viewer = page.getByRole('dialog', { name: 'Full-screen preview' });
  await expect(viewer).toBeVisible();
  await expect(viewer.getByText('mountain.jpg')).toBeVisible();
  await expect(viewer.getByTestId('preview-bytes')).toContainText('WebP', { ignoreCase: true });
  const bounds = await viewer.boundingBox();
  expect(bounds?.width).toBe(page.viewportSize()?.width);
  expect(bounds?.height).toBe(page.viewportSize()?.height);
  await viewer.getByLabel('Before and after split').fill('70');
  await expect(viewer.getByLabel('Before and after split')).toHaveValue('70');
  const handle = (await viewer.locator('.split-handle').boundingBox())!;
  await page.mouse.move(handle.x + handle.width / 2, handle.y + handle.height / 2);
  await page.mouse.down();
  await page.mouse.move(handle.x + handle.width / 2 + 60, handle.y + handle.height / 2);
  await page.mouse.up();
  await expect(viewer.getByLabel('Before and after split')).not.toHaveValue('70');
  const split = viewer.getByLabel('Before and after split');
  const stage = (await viewer.locator('.compare-stage').boundingBox())!;
  for (const value of ['0', '100']) {
    await split.fill('50');
    const center = (await viewer.locator('.split-handle').boundingBox())!;
    const y = center.y + center.height / 2;
    await page.mouse.move(center.x + center.width / 2, y);
    await page.mouse.down();
    await page.mouse.move(value === '0' ? stage.x - 2 : stage.x + stage.width + 2, y, { steps: 8 });
    await expect(split).toHaveValue(value);
    expect(await page.evaluate(() => window.getSelection()?.isCollapsed)).toBe(true);
    await page.mouse.up();
    expect(await page.evaluate(() => window.getSelection()?.isCollapsed)).toBe(true);
  }
  await split.fill('70');
  await viewer.getByRole('button', { name: '200%', exact: true }).click();
  await expect(viewer.getByRole('button', { name: '200%', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  const viewport = viewer.locator('.compare-viewport');
  await expect.poll(() => viewport.evaluate((element) => element.scrollLeft)).toBeGreaterThan(0);
  const start = await viewport.evaluate((element) => element.scrollLeft);
  const view = (await viewport.boundingBox())!;
  await page.mouse.move(view.x + view.width / 4, view.y + view.height / 2);
  await page.mouse.down();
  await page.mouse.move(view.x + view.width / 4 + 100, view.y + view.height / 2);
  await page.mouse.up();
  await expect.poll(() => viewport.evaluate((element) => element.scrollLeft)).toBeLessThan(start);
  await page.keyboard.press('Escape');
  await expect(viewer).toHaveCount(0);
  await expect(launch).toBeFocused();
  await expect(page.locator('[data-revision="1"]')).toHaveCount(1);
});

test('workspace notifications disappear automatically', async ({ page, app }) => {
  await page.goto(app.url);
  await page.getByLabel('Image files').setInputFiles([fixture('mountain.jpg')]);
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  await page.getByRole('button', { name: 'Archive finished' }).click();
  const notice = page.getByText('Finished batches archived.', { exact: true });
  await expect(notice).toBeVisible();
  await expect(notice).toBeHidden({ timeout: 3800 });
});

async function connectAgent(request: APIRequestContext, appUrl: string) {
  await expect(await request.get(appUrl)).toBeOK();
  const settings = await request.post(`${appUrl}/api/rpc`, {
    headers: { Origin: appUrl },
    data: { method: 'settings', args: {} },
  });
  expect(settings.ok()).toBe(true);
  const config = await settings.json();
  const url = config.mcp.url;
  const headers = {
    Authorization: `Bearer ${config.settings.mcpToken}`,
    Accept: 'application/json, text/event-stream',
    'MCP-Protocol-Version': '2025-11-25',
  };
  let id = 0;
  async function rpc(method: string, params: object) {
    const response = await request.post(url, { headers, data: { jsonrpc: '2.0', id: ++id, method, params } });
    expect(response.ok()).toBe(true);
    const body = await response.json();
    expect(body.error).toBeUndefined();
    return body.result;
  }
  await rpc('initialize', {
    protocolVersion: '2025-11-25',
    capabilities: {},
    clientInfo: { name: 'TinySquosh-e2e-agent', version: '1' },
  });
  return {
    url,
    headers,
    async call(name: string, args: object) {
      return (await rpc('tools/call', { name, arguments: args })).structuredContent;
    },
  };
}

test('agent compression appears in the interface, exports a real ZIP, and settings stop the MCP listener', async ({
  page,
  app,
  request,
}) => {
  await page.goto(app.url);
  const agent = await connectAgent(request, app.url);
  const { job } = await agent.call('compress_images', {
    idempotencyKey: 'browser-agent-intent',
    images: [
      {
        name: 'agent-mountain.jpg',
        dataBase64: (await readFile(fixture('mountain.jpg'))).toString('base64'),
      },
    ],
  });
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  await expect(page.getByRole('button', { name: 'agent-mountain.jpg', exact: true })).toBeVisible();
  const { filePath } = await agent.call('export_job', { jobId: job.id });
  expect((await stat(filePath)).size).toBeGreaterThan(100);
  await page.getByRole('button', { name: 'Open settings' }).click();
  await page.getByRole('switch', { name: 'Enable local MCP server' }).uncheck();
  await page.getByRole('button', { name: 'Save settings', exact: true }).click();
  await expect(page.getByRole('dialog', { name: 'Settings' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Agent connection off' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Open settings' })).toBeFocused();
  await expect(request.post(agent.url, { headers: agent.headers, data: {} })).rejects.toThrow();
});

test('an agent resumes a partial image download after restarting TinySquosh', async ({ request, app }) => {
  const agent = await connectAgent(request, app.url);
  const { job } = await agent.call('compress_images', {
    idempotencyKey: 'resume-image-download',
    images: [
      { name: 'mountain.jpg', dataBase64: (await readFile(fixture('mountain.jpg'))).toString('base64') },
    ],
    settings: { format: 'webp' },
  });
  const completed = await agent.call('get_job', { jobId: job.id, waitMs: 30000 });
  expect(completed.job.status).toBe('completed');
  const selection = { jobId: job.id, imageId: job.images[0].id };
  const before = await agent.call('export_job', selection);
  const expected = await readFile(before.filePath);
  const exportKey = before.export.key;
  const first = await agent.call('read_export', { exportKey, maxBytes: 7 });
  expect(first.nextOffset).toBe(7);
  const chunks = [Buffer.from(first.dataBase64, 'base64')];

  const reopened = await connectAgent(request, await app.restart('SIGINT'));
  const resume = { exportKey, offset: first.nextOffset };
  const expired = await reopened.call('read_export', resume);
  expect(expired.error?.code).toBe('NOT_FOUND');
  const after = await reopened.call('export_job', selection);
  expect(after.export.key).toBe(exportKey);
  let offset: number | null = first.nextOffset;
  while (offset !== null) {
    const part = await reopened.call('read_export', { exportKey, offset });
    expect(part.offset).toBe(offset);
    const bytes = Buffer.from(part.dataBase64, 'base64');
    expect(bytes.length).toBeGreaterThan(0);
    chunks.push(bytes);
    if (part.nextOffset !== null) expect(part.nextOffset).toBe(offset + bytes.length);
    offset = part.nextOffset;
  }
  expect(Buffer.concat(chunks)).toEqual(expected);
  const eof = await reopened.call('read_export', { exportKey, offset: expected.length });
  expect(eof).toMatchObject({ dataBase64: '', nextOffset: null, totalBytes: expected.length });
});

test('settings contain scrolling at the end of the dialog and unlock the workspace when closed', async ({
  page,
  app,
}) => {
  await page.setViewportSize({ width: 1100, height: 620 });
  await page.goto(app.url);
  await page.getByLabel('Image files').setInputFiles([fixture('mountain.jpg')]);
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  await page.getByRole('button', { name: 'Open settings' }).click();
  const dialog = page.getByRole('dialog', { name: 'Settings' });
  await expect(dialog.getByRole('button', { name: 'Save settings' })).toBeAttached();
  const before = await page.evaluate(() => window.scrollY);
  await dialog.hover({ position: { x: 14, y: 160 } });
  await page.mouse.wheel(0, 2000);
  await expect
    .poll(() =>
      dialog.evaluate((element) => element.scrollTop >= element.scrollHeight - element.clientHeight - 1),
    )
    .toBe(true);
  await page.mouse.wheel(0, 500);
  await page.evaluate(
    () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
  );
  expect(await page.evaluate(() => window.scrollY)).toBe(before);
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await page.mouse.wheel(0, 500);
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBeGreaterThan(before);
});

test('small screen, keyboard, safe deletion and accessibility remain usable', async ({ page, app }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  await page.goto(app.url);
  await expect(page.getByRole('button', { name: 'Choose images', exact: true })).toBeVisible();
  await page.getByRole('link', { name: 'Skip to workspace' }).focus();
  await page.keyboard.press('Enter');
  await page.getByLabel('Image files').setInputFiles([fixture('mountain.jpg')]);
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  for (const width of [320, 768, 1024, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    await expect
      .poll(() => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth))
      .toBe(true);
  }
  const result = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa']).analyze();
  expect(result.violations.filter((item) => ['serious', 'critical'].includes(item.impact ?? ''))).toEqual([]);
  await page.getByRole('button', { name: 'Clear all', exact: true }).click();
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  await page.getByRole('button', { name: 'Clear all', exact: true }).click();
  await page.getByRole('button', { name: 'Remove images', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Drop images here.' })).toBeVisible();
});

test('workspace survives a real backend process restart and archive is reversible', async ({ page, app }) => {
  await page.goto(app.url);
  await page.getByLabel('Image files').setInputFiles([fixture('mountain.jpg')]);
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  await page.goto(await app.restart());
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  await page.getByRole('button', { name: 'Archive finished', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Drop images here.' })).toBeVisible();
  await page.getByRole('button', { name: /^Archived/ }).click();
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  await page.getByRole('button', { name: 'Restore batches', exact: true }).click();
  await page.getByRole('button', { name: 'Workspace', exact: true }).click();
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
});

test('sample artwork opens in the inspector from the compact file list', async ({ page, app }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(app.url);
  await page.getByRole('button', { name: 'Try a sample batch' }).click();
  await expect(page.locator('[data-state="ready"]')).toHaveCount(3);
  await page.getByRole('button', { name: 'Inspect alpine-study.jpg' }).click();
  await expect(page.getByRole('heading', { name: 'Inspector' })).toBeFocused();
  await expect(page.getByRole('img', { name: 'Optimized image preview' })).toBeVisible();
});

test('split endpoints keep the fitted preview inside its viewport', async ({ page, app }) => {
  await page.goto(app.url);
  await page.getByLabel('Image files').setInputFiles(fixture('mountain.jpg'));
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  const viewport = page.locator('.inspector .compare-viewport');
  const split = page.getByLabel('Before and after split');
  for (const key of ['End', 'Home']) {
    await split.press(key);
    await expect(split).toHaveValue(key === 'End' ? '100' : '0');
    expect(await viewport.evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0);
    expect(await viewport.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
  }
  await page.getByRole('button', { name: '200%', exact: true }).click();
  expect(await viewport.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeGreaterThan(0);
});

test('clicking a file row inspects it while row controls act independently', async ({ page, app }) => {
  await page.goto(app.url);
  await page.getByLabel('Image files').setInputFiles([fixture('mountain.jpg'), fixture('still-life.jpg')]);
  await expect(page.locator('[data-state="ready"]')).toHaveCount(2);
  const mountain = page.getByTestId('image-row').filter({ hasText: 'mountain.jpg' });
  const stillLife = page.getByTestId('image-row').filter({ hasText: 'still-life.jpg' });
  const inspector = page.locator('.inspector-file');
  await mountain.getByRole('button', { name: 'mountain.jpg', exact: true }).press('Enter');
  await stillLife.click({ position: { x: 6, y: 6 } });
  await expect(inspector).toContainText('still-life.jpg');
  await mountain.locator('.row-savings').click();
  await expect(inspector).toContainText('mountain.jpg');
  await stillLife.getByRole('checkbox').uncheck();
  await expect(stillLife.getByRole('checkbox')).not.toBeChecked();
  await expect(inspector).toContainText('mountain.jpg');
  await stillLife.getByRole('button', { name: 'Remove still-life.jpg' }).click();
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(inspector).toContainText('mountain.jpg');
});

test('locked resize fields match the applied bounding box', async ({ page, app }) => {
  await page.goto(app.url);
  await page.getByLabel('Image files').setInputFiles(fixture('mountain.jpg'));
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  const lock = page.getByLabel('Lock aspect ratio');
  const width = page.getByLabel('Width', { exact: true });
  const height = page.getByLabel('Height', { exact: true });
  await lock.uncheck();
  await width.fill('600');
  await height.fill('100');
  await lock.check();
  await expect(width).toHaveValue('150');
  await expect(height).toHaveValue('100');
  await page.getByRole('button', { name: 'Apply to selected image' }).click();
  await expect(page.locator('[data-state="ready"][data-revision="2"]')).toContainText('150 × 100');
});

test('a failed settings request can be retried inside the dialog', async ({ page, app }) => {
  let fail = true;
  await page.route('**/api/rpc', async (route) => {
    if (fail && route.request().postDataJSON().method === 'settings') {
      fail = false;
      await route.fulfill({ status: 503, json: { error: { message: 'Settings unavailable' } } });
    } else await route.continue();
  });
  await page.goto(app.url);
  await page.getByRole('button', { name: 'Open settings' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('button', { name: 'Retry' }).click();
  await expect(dialog.getByRole('heading', { name: 'Agent connection' })).toBeVisible();
  await dialog.getByRole('button', { name: 'Close settings' }).click();
  await expect(page.getByRole('button', { name: 'Choose images' })).toBeVisible();
});

test('import Retry survives polling and replays the same submission after a lost response', async ({
  page,
  app,
}) => {
  const keys: string[] = [];
  page.on('request', (request) => {
    const url = new URL(request.url());
    if (url.pathname === '/api/import') keys.push(url.searchParams.get('key')!);
  });
  await page.addInitScript(() => {
    const browser: Window = window;
    const send = browser.fetch.bind(browser);
    let loseResponse = true;
    browser.fetch = async (input, init) => {
      const result = await send(input, init);
      if (loseResponse && new URL(result.url).pathname === '/api/import' && result.ok) {
        loseResponse = false;
        throw new Error('Import response lost');
      }
      return result;
    };
  });
  await page.goto(app.url);
  await page.getByLabel('Image files').setInputFiles(fixture('mountain.jpg'));
  const banner = page.getByRole('alert').filter({ hasText: 'Import response lost' });
  await expect(banner).toBeVisible();
  await expect(page.locator('[data-state="ready"]')).toHaveCount(1);
  await banner.getByRole('button', { name: 'Retry' }).click();
  await expect(banner).toHaveCount(0);
  await expect.poll(() => keys.length).toBe(2);
  expect(keys[1]).toBe(keys[0]);
  await expect(page.locator('[data-testid="image-row"]')).toHaveCount(1);
});
