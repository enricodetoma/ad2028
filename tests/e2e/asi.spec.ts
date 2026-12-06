import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';

const headers = readFileSync(new URL('../../web/public/_headers', import.meta.url), 'utf8');
const csp = /Content-Security-Policy:\s*(.+)/.exec(headers)?.[1]?.trim() ?? '';

test('ASI Crisis scenario surfaces the ASI Threat panel, uprising quarantine, and clean CSP execution', async ({
  page,
}) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => {
    if (m.type() === 'error' || /content security policy|violat/i.test(m.text())) {
      errors.push(m.text());
    }
  });
  await page.addInitScript(() => {
    document.addEventListener('securitypolicyviolation', (e) =>
      console.error(`violation: ${e.violatedDirective} ${e.blockedURI}`),
    );
  });
  await page.route('**/*', async (route) => {
    try {
      const response = await route.fetch();
      await route.fulfill({
        response,
        headers: { ...response.headers(), 'Content-Security-Policy': csp },
      });
    } catch {
      // Ignore aborted requests on page close.
    }
  });

  await page.goto('/#seed=42&opponents=2&radius=24');
  await expect(page.locator('#turn-label')).toHaveText(/\S/, { timeout: 20_000 });
  await page.locator('#btn-new').click();
  await page.locator('#ng-mode').selectOption('asi_crisis');
  await page.locator('#ng-start').click();
  await expect(page.locator('#turn-label')).toHaveText('Turn 1');

  const panel = page.locator('#panel-asi');
  await expect(panel).toBeVisible();
  await expect(panel).toContainText(/Status:/);
  await expect(panel).toContainText(/Compute research:/);

  // Queue a Compute Core on an adjacent valid hex to accelerate discovery.
  const buildings = page.locator('#panel-build');
  await buildings.getByRole('button', { name: /Compute Core/i }).click();
  await page.locator('#map').focus();
  for (const key of ['ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowLeft', 'ArrowUp', 'ArrowUp']) {
    await page.keyboard.press(key);
    await page.keyboard.press('Enter');
    if (!/^0 /.test((await page.locator('#pending').textContent()) ?? '')) break;
  }

  // Advance turns until ASI uprising occurs (or cap at 60 turns).
  let uprising = false;
  for (let i = 0; i < 60; i++) {
    const text = (await panel.textContent()) ?? '';
    if (text.includes('Status: Uprising') || text.includes('EARTH LOST')) {
      uprising = true;
      break;
    }
    if (text.includes('Status: Total Defeat')) break;
    await page.locator('#end-turn').click();
    await expect(page.locator('#turn-label')).toHaveText(`Turn ${i + 2}`);
  }
  expect(uprising).toBe(true);
  await expect(panel).toContainText('EARTH LOST');

  // If the player still holds an un-severed base, quarantine it with Air-Gap Base.
  const airgapBtn = panel.getByRole('button', { name: 'Air-Gap Base' }).first();
  if (await airgapBtn.isVisible()) {
    await airgapBtn.click();
    await expect(page.locator('#pending')).not.toHaveText(/^0 /);
    await page.locator('#end-turn').click();
  }

  expect(errors).toEqual([]);
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});
