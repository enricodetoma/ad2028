import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';

const headers = readFileSync(new URL('../../web/public/_headers', import.meta.url), 'utf8');
const csp = /Content-Security-Policy:\s*(.+)/.exec(headers)?.[1]?.trim() ?? '';

test('Pluto scenario displays the new art and launches craft to Enceladus and Charon', async ({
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
  await page.locator('#btn-new').click();
  await page.locator('#ng-mode').selectOption('pluto_scenario');
  const atlas = page.waitForResponse('**/interstellar-icons-*.webp');
  await page.locator('#ng-start').click();
  expect((await atlas).ok()).toBe(true);
  await expect(
    page.locator('#layer-tabs').getByRole('button', { name: 'Pluto', exact: true }),
  ).toHaveAttribute('aria-pressed', 'true');

  const buildings = page.locator('#panel-build');
  const goals = page.locator('#panel-goals');
  const orbit = page.locator('#panel-orbit');
  for (const name of [
    'Glacier extractor',
    'Cryo-caldera tap',
    'Kuiper beacon',
    'Interstellar drydock',
  ]) {
    await expect(
      buildings.getByRole('button', { name: new RegExp(name, 'i') }).locator('.interstellar-icon'),
    ).toBeVisible();
  }
  for (const name of ['Kuiper outpost', 'Astrobiology synthesis', 'Beyond the Solar System']) {
    const item = goals.getByRole('listitem').filter({ hasText: name });
    await expect(item.locator('.interstellar-icon')).toBeVisible();
    await expect(item.getByRole('progressbar')).toBeVisible();
  }
  await expect(
    orbit.getByRole('button', { name: 'Launch the interstellar expedition' }),
  ).toBeDisabled();
  await expect(orbit.getByText('Enceladus refueling and plume telemetry')).toBeVisible();
  await page.locator('#launch-node').selectOption('enceladus_refuel');
  await expect(page.locator('#launch-kind option')).toHaveCount(3);
  await page.locator('#launch-kind').selectOption('plume_spectrometer');
  await expect(
    orbit.locator('.launch label + .launch-craft-preview .interstellar-icon'),
  ).toBeVisible();
  await orbit.getByRole('button', { name: 'Queue launch', exact: true }).click();

  await buildings.getByRole('button', { name: /Kuiper beacon/i }).click();
  await page.locator('#map').focus();
  for (const key of ['ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowLeft', 'ArrowUp', 'ArrowUp']) {
    await page.keyboard.press(key);
    await page.keyboard.press('Enter');
    if (/^2 /.test((await page.locator('#pending').textContent()) ?? '')) break;
  }
  await expect(page.locator('#pending')).toHaveText(/^2 /);
  for (let turn = 2; turn <= 5; turn++) {
    await page.locator('#end-turn').click();
    await expect(page.locator('#turn-label')).toHaveText(`Turn ${turn}`);
  }
  await page.locator('#launch-node').selectOption('charon_l1');
  await expect(page.locator('#launch-kind option')).toHaveCount(1);
  await expect(page.locator('#launch-kind')).toHaveValue('charon_optical_relay');
  await orbit.getByRole('button', { name: 'Queue launch', exact: true }).click();
  await page.locator('#end-turn').click();
  await expect(page.locator('#turn-label')).toHaveText('Turn 6');
  const relayNode = orbit.getByRole('listitem').filter({ hasText: 'Charon L1' });
  await expect(relayNode).toContainText('1 of 12 slots');
});
