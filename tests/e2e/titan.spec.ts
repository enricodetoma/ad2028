import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Browser, type Page } from '@playwright/test';

const START = '/#seed=2028&opponents=1&radius=18';
const TITAN_ATLAS = '**/titan-terrain-*.webp';
const TITAN_GLOBE = '**/titan-globe-*.webp';
const headers = readFileSync(new URL('../../web/public/_headers', import.meta.url), 'utf8');
const CSP = /Content-Security-Policy:\s*(.+)/.exec(headers)?.[1]?.trim() ?? '';

async function cleanStorage(page: Page, lang?: 'en' | 'it'): Promise<void> {
  await page.addInitScript((l) => {
    try {
      if (sessionStorage.getItem('e2e-titan-cleared')) return;
      sessionStorage.setItem('e2e-titan-cleared', '1');
      localStorage.clear();
      indexedDB.deleteDatabase('ad2028');
      if (l) localStorage.setItem('ad2028.lang', l);
    } catch {
      // Storage may be unavailable.
    }
  }, lang);
}

async function ready(page: Page): Promise<void> {
  await expect(page.locator('#turn-label')).toHaveText(/\S/, { timeout: 20_000 });
}

async function startTitanScenario(page: Page): Promise<void> {
  await page.goto(START);
  await ready(page);
  await page.locator('#btn-new').click();
  await page.locator('#ng-seed').fill('2028');
  await page.locator('#ng-opponents').fill('1');
  await page.locator('#ng-radius').fill('18');
  await page.locator('#ng-mode').selectOption('titan_scenario');
  await page.locator('#ng-start').click();
  await expect(page.locator('#new-game-dialog')).toBeHidden();
  await expect(page.locator('#panel-colony')).toContainText(/Phase 3|Fase 3/, { timeout: 20_000 });
}

async function waitForImages(page: Page, urls: string[]): Promise<void> {
  await page.evaluate(async (imgUrls) => {
    await Promise.all(
      imgUrls.map(async (url) => {
        const image = new Image();
        image.src = url;
        await image.decode();
      }),
    );
    await new Promise<void>((resolve) =>
      requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
    );
  }, urls);
}

async function mapPixels(page: Page): Promise<string> {
  const image = await page.evaluate(
    () => document.querySelector<HTMLCanvasElement>('#map canvas')?.toDataURL() ?? '',
  );
  return createHash('sha256').update(image).digest('hex');
}

async function queueTitanBuildNearColony(page: Page, kind: RegExp): Promise<void> {
  await page.getByRole('button', { name: kind }).first().click();
  await page.locator('#map').focus();
  // Move to (-3, -3) relative to colony and snake across the 7x7 axial window covering build range 3.
  for (let i = 0; i < 3; i++) await page.keyboard.press('ArrowLeft');
  for (let i = 0; i < 3; i++) await page.keyboard.press('ArrowUp');
  for (let row = 0; row < 7; row++) {
    const dir = row % 2 === 0 ? 'ArrowRight' : 'ArrowLeft';
    for (let col = 0; col < 7; col++) {
      await page.keyboard.press('Enter');
      if (!/^0 /.test((await page.locator('#pending').textContent()) ?? '')) return;
      if (col < 6) await page.keyboard.press(dir);
    }
    if (row < 6) await page.keyboard.press('ArrowDown');
  }
  throw new Error(`no nearby hex accepted ${String(kind)}`);
}

test('Titan scenario renders HUD, textures, build + turn advance, and 3D orbit view cleanly', async ({
  page,
}) => {
  await cleanStorage(page);
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));

  const atlasPromise = page.waitForResponse(TITAN_ATLAS);
  await startTitanScenario(page);
  const atlas = await atlasPromise;
  await waitForImages(page, [atlas.url()]);

  // Colony shows 9 resources (Hydrocarbons included), 3 Titan goals, and ocean/weather panel.
  await expect(page.locator('#panel-colony tbody tr')).toHaveCount(9);
  await expect(page.locator('#panel-colony')).toContainText('Hydrocarbons');
  await expect(page.locator('#panel-goals li')).toHaveCount(3);
  await expect(page.locator('#panel-climate')).toContainText('Titan ocean mapping');
  await expect(page.locator('#panel-climate')).toContainText('Titan weather:');

  // Terrain textures toggle changes canvas rendering for Titan atlas.
  const textured = await mapPixels(page);
  await page.locator('#btn-settings').click();
  await page.locator('#set-terrain-textures').uncheck();
  await page.locator('#settings-close').click();
  await expect.poll(() => mapPixels(page)).not.toBe(textured);
  await page.locator('#btn-settings').click();
  await page.locator('#set-terrain-textures').check();
  await page.locator('#settings-close').click();

  // Layer switcher shows unlocked Moon, Mars, Titan surface tabs plus Orbit.
  const tabs = page.locator('#layer-tabs button');
  await expect(tabs).toHaveCount(4);
  await expect(page.locator('#layer-tabs button[aria-pressed="true"]')).toContainText('Titan');

  // Queue a Methane harvester and advance turn.
  await queueTitanBuildNearColony(page, /Methane harvester/);
  await expect(page.locator('#panel-orders li')).toHaveCount(1);
  await page.locator('#end-turn').click();
  await expect(page.locator('#turn-label')).toHaveText('Turn 2');
  await expect(page.locator('#panel-log')).toContainText('Methane harvester');
  await expect(page.locator('#panel-orders li')).toHaveCount(0);

  // Switch to the Moon layer and advance turns until the Methane harvester finishes:
  // the inactive Titan tab displays a non-colour-only completed badge.
  await page.locator('#layer-tabs').getByRole('button', { name: 'the Moon' }).click();
  await expect(page.locator('#layer-tabs button[aria-pressed="true"]')).toContainText('the Moon');
  for (let t = 2; t <= 5; t++) {
    if ((await page.locator('#layer-tabs .layer-badge-completed').count()) > 0) break;
    await page.locator('#end-turn').click();
    await expect(page.locator('#turn-label')).toHaveText(`Turn ${t + 1}`);
  }
  await expect(
    page.locator('#layer-tabs button', { hasText: 'Titan' }).locator('.layer-badge-completed'),
  ).toContainText('✓ Built');

  // Open 3D orbit view (loads lazy chunk + Titan globe texture if WebGL is active).
  const globePromise = page.waitForResponse(TITAN_GLOBE).catch(() => null);
  await page.getByRole('button', { name: 'Open 3D orbit view' }).click();
  await expect(page.locator('#orbit-canvas canvas, #orbit-note:not(:empty)').first()).toBeVisible();
  await globePromise;
  expect(errors).toEqual([]);
});

test('Titan scenario runs under production CSP with zero violations', async ({ page }) => {
  await cleanStorage(page);
  await page.route('**/*', async (route) => {
    try {
      const response = await route.fetch();
      await route.fulfill({
        response,
        headers: { ...response.headers(), 'content-security-policy': CSP },
      });
    } catch {
      // Closed while request in flight.
    }
  });
  const violations: string[] = [];
  page.on('console', (m) => /content security policy|violat/i.test(m.text()) && violations.push(m.text()));
  page.on('pageerror', (e) => violations.push(e.message));
  await page.addInitScript(() => {
    document.addEventListener('securitypolicyviolation', (e) =>
      console.error(`violation: ${e.violatedDirective} ${e.blockedURI}`),
    );
  });

  const atlasPromise = page.waitForResponse(TITAN_ATLAS);
  await startTitanScenario(page);
  await atlasPromise;
  const titanFill = page.locator('#panel-climate .meter .fill.titan');
  await expect(titanFill).toBeAttached();
  const width = await titanFill.evaluate((el) => (el as HTMLElement).style.width);
  expect(width).toMatch(/%$/);
  await page.getByRole('button', { name: 'Open 3D orbit view' }).click();
  await expect(page.locator('#orbit-canvas canvas, #orbit-note:not(:empty)').first()).toBeVisible();
  expect(violations).toEqual([]);
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});

for (const lang of ['en', 'it'] as const) {
  test(`Titan scenario accessibility (${lang})`, async ({ page }) => {
    await cleanStorage(page, lang);
    await page.goto(START);
    await ready(page);
    await page.locator('#btn-new').click();
    await page.locator('#ng-seed').fill('2028');
    await page.locator('#ng-opponents').fill('1');
    await page.locator('#ng-radius').fill('18');
    await page.locator('#ng-mode').selectOption('titan_scenario');
    await page.locator('#ng-start').click();
    await expect(page.locator('#new-game-dialog')).toBeHidden();
    await expect(page.locator('#panel-colony tbody tr')).toHaveCount(9, { timeout: 20_000 });

    const { violations } = await new AxeBuilder({ page })
      .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
      .analyze();
    const bad = violations.filter((v) => v.impact === 'serious' || v.impact === 'critical');
    const summary = bad.map(
      (v) =>
        `${v.id} (${v.impact}): ${v.nodes
          .map((n) => n.target.join(' '))
          .slice(0, 3)
          .join(' | ')}`,
    );
    expect(summary, `Titan a11y (${lang}): ${summary.join('\n')}`).toEqual([]);
  });
}

async function newOnlinePlayer(browser: Browser): Promise<Page> {
  const context = await browser.newContext({ viewport: { width: 1400, height: 900 } });
  const page = await context.newPage();
  await cleanStorage(page);
  return page;
}

test('host and guest play a Titan scenario turn through the relay', async ({ browser }) => {
  const host = await newOnlinePlayer(browser);
  const guest = await newOnlinePlayer(browser);

  await host.goto('/');
  await ready(host);
  await host.locator('#btn-host').click();
  await host.locator('#host-seats').fill('2');
  await host.locator('#host-mode').selectOption('titan_scenario');
  await host.locator('#host-seed').fill('2028');
  await host.locator('#host-form button[type=submit]').click();
  await expect(host.locator('#lobby-dialog')).toBeVisible();
  const link = await host.locator('#invite-link').inputValue();
  expect(link).toMatch(/#room=[A-Z0-9]{6}$/);

  await guest.goto(link);
  await expect(guest.locator('#join-dialog')).toBeVisible();
  await guest.locator('#join-name').fill('Huygens');
  await guest.locator('#join-form button[type=submit]').click();
  await expect(guest.locator('#lobby-dialog')).toBeVisible();

  await expect(host.locator('#lobby-body')).toContainText('Huygens');
  await expect(host.locator('#lobby-body')).toContainText('connected');
  await host.getByRole('button', { name: 'Start game' }).click();

  await expect(host.locator('#lobby-dialog')).toBeHidden({ timeout: 20_000 });
  await expect(guest.locator('#lobby-dialog')).toBeHidden({ timeout: 20_000 });
  await expect(host.locator('#panel-colony tbody tr')).toHaveCount(9, { timeout: 20_000 });
  await expect(guest.locator('#panel-colony tbody tr')).toHaveCount(9, { timeout: 20_000 });

  await guest.locator('#end-turn').click();
  await expect(host.locator('#net-status')).toContainText('Waiting for 1 player');
  await host.locator('#end-turn').click();

  await expect(host.locator('#turn-label')).toHaveText('Turn 2');
  await expect(guest.locator('#turn-label')).toHaveText('Turn 2', { timeout: 20_000 });
  await host.context().close();
  await guest.context().close();
});
