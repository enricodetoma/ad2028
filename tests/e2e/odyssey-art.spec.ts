import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';

const headers = readFileSync(new URL('../../web/public/_headers', import.meta.url), 'utf8');
const csp = /Content-Security-Policy:\s*(.+)/.exec(headers)?.[1]?.trim() ?? '';
const atlas = '**/odyssey-icons-*.webp';
const ceresGoals = ['Ceres foothold', 'Belt stepping stone', 'Prebiotic survey'];

const scenarios = [
  {
    mode: 'ceres_scenario',
    buildings: ['Brine extractor', 'Organic clay lab', 'Solar concentrator', 'Belt drydock'],
    goals: ceresGoals,
  },
  {
    mode: 'europa_scenario',
    buildings: [
      'Ice-vault habitat',
      'Radiolysis collector',
      'Tidal harness',
      'Cryobot dock',
      'Astrobiology lab',
      'Jovian launchpad',
    ],
    goals: [...ceresGoals, 'Shielded sub-ice colony', 'Jovian infrastructure', 'Ocean life search'],
  },
];

for (const { mode, buildings, goals } of scenarios) {
  test(`${mode} shows distinct building and objective illustrations under production CSP`, async ({
    page,
  }) => {
    await page.route('**/*', async (route) => {
      const response = await route.fetch();
      await route.fulfill({
        response,
        headers: { ...response.headers(), 'Content-Security-Policy': csp },
      });
    });
    await page.goto('/#seed=2028&opponents=1&radius=18');
    await expect(page.locator('#turn-label')).toHaveText(/\S/);
    await expect(page.locator('.odyssey-icon')).toHaveCount(0);

    await page.locator('#btn-new').click();
    await page.locator('#ng-mode').selectOption(mode);
    const artResponse = page.waitForResponse(atlas);
    await page.locator('#ng-start').click();
    const response = await artResponse;
    expect(response.ok()).toBe(true);
    expect(response.headers()['content-type']).toContain('image/webp');

    const buildPanel = page.locator('#panel-build');
    const goalsPanel = page.locator('#panel-goals');
    for (const name of buildings) {
      const button = buildPanel.getByRole('button', { name: new RegExp(name, 'i') });
      await expect(button.locator('.odyssey-icon')).toBeVisible();
    }
    for (const name of goals) {
      const goal = goalsPanel.getByRole('listitem').filter({ hasText: name });
      await expect(goal.locator('.odyssey-icon')).toBeVisible();
      await expect(goal.getByRole('progressbar')).toBeVisible();
    }

    const icons = page.locator('#panel-build .odyssey-icon, #panel-goals .odyssey-icon');
    await expect(icons).toHaveCount(buildings.length + goals.length);
    const cells = await icons.evaluateAll((elements) =>
      elements.map((element) => getComputedStyle(element).backgroundPosition),
    );
    expect(new Set(cells).size).toBe(cells.length);
  });
}
