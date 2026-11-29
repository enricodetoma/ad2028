import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';

// The production Content-Security-Policy (web/public/_headers) is applied to every response, because
// `vite preview` ignores that file. Any violation (inline style attribute, worker, wasm, ...) fails the test.
const headers = readFileSync(new URL('../../web/public/_headers', import.meta.url), 'utf8');
const CSP = /Content-Security-Policy:\s*(.+)/.exec(headers)?.[1]?.trim() ?? '';

test('the production CSP is present and the game runs under it without violations', async ({ page }) => {
  expect(CSP).toContain("default-src 'self'");
  await page.route('**/*', async (route) => {
    try {
      const response = await route.fetch();
      await route.fulfill({ response, headers: { ...response.headers(), 'content-security-policy': CSP } });
    } catch {
      // The page closed while a request was in flight.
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
  await page.goto('/#seed=2028&opponents=2&radius=24');
  await expect(page.locator('#turn-label')).toHaveText('Turn 1', { timeout: 20_000 });
  // The climate meter and swatches rely on dynamic styles; the orbit view loads a lazy chunk and WebGL.
  await expect(page.locator('#panel-climate .meter .fill')).toBeVisible();
  const width = await page.locator('#panel-climate .meter .fill').evaluate((el) => (el as HTMLElement).style.width);
  expect(width).toMatch(/%$/);
  await page.locator('#end-turn').click();
  await expect(page.locator('#turn-label')).toHaveText('Turn 2');
  await page.getByRole('button', { name: 'Open 3D orbit view' }).click();
  await expect(page.locator('#orbit-canvas canvas, #orbit-note:not(:empty)').first()).toBeVisible();
  expect(violations).toEqual([]);
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});
