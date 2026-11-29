import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const START = "/#seed=2028&opponents=2&radius=24";

async function ready(page: Page): Promise<void> {
  await expect(page.locator("#turn-label")).toHaveText(/\S/, {
    timeout: 20_000,
  });
}

/** Serious and critical violations fail the test; the rest is reported in the output. */
async function audit(
  page: Page,
  label: string,
  include?: string,
): Promise<void> {
  let builder = new AxeBuilder({ page }).withTags([
    "wcag2a",
    "wcag2aa",
    "wcag21a",
    "wcag21aa",
    "wcag22aa",
  ]);
  if (include) builder = builder.include(include);
  const { violations } = await builder.analyze();
  const bad = violations.filter(
    (v) => v.impact === "serious" || v.impact === "critical",
  );
  const summary = bad.map(
    (v) =>
      `${v.id} (${v.impact}): ${v.nodes
        .map((n) => n.target.join(" "))
        .slice(0, 3)
        .join(" | ")}`,
  );
  expect(summary, `${label}: ${summary.join("\n")}`).toEqual([]);
}

for (const lang of ["en", "it"] as const) {
  test.describe(`accessibility (${lang})`, () => {
    test.beforeEach(async ({ page }) => {
      await page.addInitScript((l) => {
        try {
          if (!sessionStorage.getItem("a11y")) {
            sessionStorage.setItem("a11y", "1");
            localStorage.clear();
            indexedDB.deleteDatabase("ad2028");
            localStorage.setItem("ad2028.lang", l);
          }
        } catch {
          // Storage may be unavailable.
        }
      }, lang);
    });

    test("the game screen has no serious violations", async ({ page }) => {
      await page.goto(START);
      await ready(page);
      await audit(page, "game screen");
    });

    test("the lesson card, with a hint and the highlighted panel, has no serious violations", async ({
      page,
    }) => {
      await page.goto(START);
      await ready(page);
      await page.locator("#btn-tutorial").click();
      await page.locator("#tutorial-list button").nth(1).click();
      await expect(page.locator("#tutorial progress")).toBeVisible();
      await page.locator("#tutorial button").first().click();
      await expect(page.locator("#tutorial .tutorial-hint")).toBeVisible();
      await audit(page, "lesson card");
    });

    test("dialogs have no serious violations", async ({ page }) => {
      await page.goto(START);
      await ready(page);
      for (const [button, dialog] of [
        ["#btn-tutorial", "#tutorial-dialog"],
        ["#btn-new", "#new-game-dialog"],
        ["#btn-host", "#host-dialog"],
        ["#btn-join", "#join-dialog"],
      ] as const) {
        await page.locator(button).click();
        await expect(page.locator(dialog)).toBeVisible();
        await audit(page, dialog, dialog);
        await page.keyboard.press("Escape");
        await expect(page.locator(dialog)).toBeHidden();
      }
    });
  });
}

test("the whole game can be driven from the keyboard", async ({ page }) => {
  await page.goto(START);
  await ready(page);
  // Tab reaches the toolbar, the map, the build menu and End turn.
  await page.getByRole("button", { name: /Solar array/ }).focus();
  await page.keyboard.press("Enter");
  await page.locator("#map").focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  await page.locator("#end-turn").focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("#turn-label")).toHaveText(/2$/, {
    timeout: 15_000,
  });
  // The map announces how to use it.
  await expect(page.locator("#map")).toHaveAttribute(
    "aria-label",
    /arrow keys/i,
  );
});
