import { expect, test, type Page } from '@playwright/test';

const KEY = /\b(?:app|menu|panel|build|info|goal|building|resource|orbit|satellite|superpower|reject|event|error|host|lobby|join|net|newgame|turn|tutorial|diplomacy|relation|treaty|draft|climate|colony|cargo|legend|phase|rival|victory|player|log)\.[a-z0-9_.]+\b/;

async function open(page: Page, query: string, lang: string): Promise<void> {
  await page.addInitScript((l) => {
    try {
      if (!sessionStorage.getItem('i18n')) {
        sessionStorage.setItem('i18n', '1');
        localStorage.clear();
        indexedDB.deleteDatabase('ad2028');
        localStorage.setItem('ad2028.lang', l);
      }
    } catch {
      // Storage may be unavailable.
    }
  }, lang);
  await page.goto(`/${query}#seed=2028&opponents=2&radius=24`);
  await expect(page.locator('#turn-label')).toHaveText(/\S/, { timeout: 20_000 });
}

for (const lang of ['en', 'it']) {
  for (const query of ['', '?pseudo=1']) {
    test(`no untranslated keys on any screen (${lang}${query})`, async ({ page }) => {
      await open(page, query, lang);
      // Visit the dialogs and a turn so event and orders text is exercised too.
      await page.locator('#panel-build .build-btn').nth(2).click(); // the solar array, in any language
      await page.locator('#map').focus();
      await page.keyboard.press('ArrowRight');
      await page.keyboard.press('Enter');
      await page.locator('#end-turn').click();
      await expect(page.locator('#turn-label')).toHaveText(/2/, { timeout: 15_000 });
      for (const dialog of ['#btn-new', '#btn-host', '#btn-join', '#btn-tutorial']) {
        await page.locator(dialog).click();
        await page.keyboard.press('Escape');
      }
      const text = await page.locator('body').innerText();
      expect(text.match(KEY)?.[0], `untranslated key in ${lang}${query}`).toBeUndefined();
      if (query) {
        await expect(page.locator('#turn-label')).toHaveText(/^\[.*\]$/);
        // Pseudo text is longer: the layout must not scroll horizontally.
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
        expect(overflow).toBeLessThanOrEqual(0);
      }
    });
  }
}
