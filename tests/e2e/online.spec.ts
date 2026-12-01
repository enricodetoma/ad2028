import { expect, test, type Browser, type Page } from '@playwright/test';

async function clean(page: Page): Promise<void> {
  await page.addInitScript(() => {
    try {
      if (sessionStorage.getItem('e2e-cleared')) return;
      sessionStorage.setItem('e2e-cleared', '1');
      localStorage.clear();
      indexedDB.deleteDatabase('ad2028');
    } catch {
      // Storage may be unavailable.
    }
  });
}

async function newPlayer(browser: Browser): Promise<Page> {
  const context = await browser.newContext({ viewport: { width: 1400, height: 900 } });
  const page = await context.newPage();
  await clean(page);
  return page;
}

async function hostRoom(page: Page): Promise<string> {
  await page.goto('/');
  await expect(page.locator('#turn-label')).toHaveText(/\S/, { timeout: 20_000 });
  await page.locator('#btn-host').click();
  await page.locator('#host-seats').fill('3');
  await page.locator('#host-form button[type=submit]').click();
  await expect(page.locator('#lobby-dialog')).toBeVisible();
  const link = await page.locator('#invite-link').inputValue();
  expect(link).toMatch(/#room=[A-Z0-9]{6}$/);
  return link;
}

async function joinRoom(page: Page, link: string, name: string): Promise<void> {
  await page.goto(link);
  await expect(page.locator('#join-dialog')).toBeVisible();
  await page.locator('#join-name').fill(name);
  await page.locator('#join-form button[type=submit]').click();
  await expect(page.locator('#lobby-dialog')).toBeVisible();
  await expect(page.locator('#lobby-body')).toContainText('Waiting for the host');
}

test('host and guest play a turn together through the relay', async ({ browser }) => {
  const host = await newPlayer(browser);
  const guest = await newPlayer(browser);
  const link = await hostRoom(host);
  await joinRoom(guest, link, 'Ada');

  // The host sees the guest in the lobby, then starts the game.
  await expect(host.locator('#lobby-body')).toContainText('Ada');
  await expect(host.locator('#lobby-body')).toContainText('connected');
  await host.getByRole('button', { name: 'Start game' }).click();
  await expect(host.locator('#lobby-dialog')).toBeHidden();
  await expect(host.locator('#turn-label')).toHaveText('Turn 1');
  await expect(guest.locator('#lobby-dialog')).toBeHidden({ timeout: 20_000 });
  await expect(guest.locator('#turn-label')).toHaveText('Turn 1');

  // Fog of war: each player's colony panel and rivals list come from its own view.
  await expect(guest.locator('#panel-rivals li')).toHaveCount(2);
  await expect(host.locator('#panel-rivals li')).toHaveCount(2);

  // The guest ends its turn first; the host sees it is being waited for, then ends too.
  await guest.locator('#end-turn').click();
  await expect(host.locator('#net-status')).toContainText('Waiting for 1 player');
  await host.locator('#end-turn').click();
  await expect(host.locator('#turn-label')).toHaveText('Turn 2');
  await expect(guest.locator('#turn-label')).toHaveText('Turn 2', { timeout: 20_000 });
  await host.context().close();
  await guest.context().close();
});

test('a guest that reloads rejoins its seat and keeps playing', async ({ browser }) => {
  const host = await newPlayer(browser);
  const guest = await newPlayer(browser);
  const link = await hostRoom(host);
  await joinRoom(guest, link, 'Grace');
  // Start only once the host's lobby lists the guest as connected; otherwise the seat can start as an AI seat.
  await expect(host.locator('#lobby-body')).toContainText('Grace');
  await expect(host.locator('#lobby-body')).toContainText('connected');
  await host.getByRole('button', { name: 'Start game' }).click();
  await expect(guest.locator('#turn-label')).toHaveText('Turn 1', { timeout: 20_000 });

  await guest.reload();
  await expect(guest.locator('#turn-label')).toHaveText('Turn 1', { timeout: 20_000 });

  await guest.locator('#end-turn').click();
  await host.locator('#end-turn').click();
  await expect(guest.locator('#turn-label')).toHaveText('Turn 2', { timeout: 20_000 });
  await host.context().close();
  await guest.context().close();
});

test('a third guest finds the room full and the relay refuses a bad code', async ({ browser }) => {
  const host = await newPlayer(browser);
  const link = await hostRoom(host);
  const a = await newPlayer(browser);
  const b = await newPlayer(browser);
  const c = await newPlayer(browser);
  await joinRoom(a, link, 'A');
  await joinRoom(b, link, 'B');
  await c.goto(link);
  await c.locator('#join-name').fill('C');
  await c.locator('#join-form button[type=submit]').click();
  await expect(c.locator('#lobby-body')).toContainText('The room is full', { timeout: 15_000 });
  const d = await newPlayer(browser);
  await d.goto('/');
  await d.locator('#btn-join').click();
  await d.locator('#join-code').fill('0000');
  await d.locator('#join-form button[type=submit]').click();
  await expect(d.locator('#join-error')).toBeVisible();
  for (const p of [host, a, b, c, d]) await p.context().close();
});

test('lobby teams unlock map pings for teammates only', async ({ browser }) => {
  const host = await newPlayer(browser);
  const guest = await newPlayer(browser);
  const link = await hostRoom(host);
  await joinRoom(guest, link, 'Team');
  // Put host (seat 1) and the guest (seat 2) on the same team.
  const selects = host.locator('#lobby-body select');
  await selects.nth(0).selectOption('1');
  await selects.nth(1).selectOption('1');
  await host.getByRole('button', { name: 'Start game' }).click();
  await expect(guest.locator('#turn-label')).toHaveText('Turn 1', { timeout: 20_000 });
  await expect(guest.locator('#panel-diplomacy')).toContainText('teammate');
  await guest.locator('#map').focus();
  await guest.keyboard.press('ArrowRight');
  await expect(guest.getByRole('button', { name: 'Ping this hex for your team' })).toBeVisible();
  await guest.getByRole('button', { name: 'Ping this hex for your team' }).click();
  // The host sees its teammate's colony thanks to shared vision from turn 1.
  await expect(host.locator('#panel-diplomacy')).toContainText('teammate');
  await host.context().close();
  await guest.context().close();
});
