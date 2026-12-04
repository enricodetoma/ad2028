import { createHash } from "node:crypto";
import { expect, test, type Page } from "@playwright/test";
import { PROTOCOL_VERSION } from "../../web/src/protocol";

const START = "/#seed=2028&opponents=2&radius=24";
const LUNAR_ATLAS = "**/lunar-terrain-*.webp";
const BUILDING_ATLAS = "**/building-materials-*.webp";
const MARS_ATLAS = "**/mars-terrain-*.webp";

async function ready(page: Page): Promise<void> {
  await expect(page.locator("#turn-label")).toHaveText(/\S/, {
    timeout: 20_000,
  });
}

async function turn(page: Page): Promise<number> {
  const text = (await page.locator("#turn-label").textContent()) ?? "";
  return Number(text.replace(/\D+/g, ""));
}

/** Selects a building and confirms the first adjacent hex the keyboard cursor accepts. */
async function queueBuildNextToBase(page: Page, kind: RegExp): Promise<void> {
  await page.getByRole("button", { name: kind }).first().click();
  await page.locator("#map").focus();
  for (const key of [
    "ArrowRight",
    "ArrowDown",
    "ArrowLeft",
    "ArrowLeft",
    "ArrowUp",
    "ArrowUp",
  ]) {
    await page.keyboard.press(key);
    await page.keyboard.press("Enter");
    if (!/^0 /.test((await page.locator("#pending").textContent()) ?? ""))
      return;
  }
  throw new Error("no adjacent hex accepted the building");
}

test.beforeEach(async ({ page, context }) => {
  await context.clearCookies();
  // Start every test from empty storage, but only once per tab so that a reload keeps its save.
  await page.addInitScript(() => {
    try {
      if (sessionStorage.getItem("e2e-cleared")) return;
      sessionStorage.setItem("e2e-cleared", "1");
      localStorage.clear();
      indexedDB.deleteDatabase("ad2028");
    } catch {
      // Storage may be unavailable; the app must still work.
    }
  });
});

test("a new game shows the colony, fog of war and no console errors", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  await page.goto(START);
  await ready(page);
  await expect(page.locator("#turn-label")).toHaveText("Turn 1");
  await expect(page.locator("#panel-colony tbody tr")).toHaveCount(8);
  await expect(page.locator("#panel-goals li")).toHaveCount(4);
  await expect(page.locator("#panel-rivals li")).toHaveCount(2);
  expect(errors).toEqual([]);
});

test("hovering a hex describes it in a box and hides it when the pointer leaves", async ({
  page,
}) => {
  await page.goto(START);
  await ready(page);
  const tip = page.locator(".hover-tip");
  await expect(tip).toBeHidden();
  const box = await page.locator("#map").boundingBox();
  if (!box) throw new Error("map has no box");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await expect(tip).toBeVisible();
  await expect(tip).toContainText(/Hex -?\d+, -?\d+/);
  await page.mouse.move(box.x + box.width + 50, box.y + box.height + 50);
  await expect(tip).toBeHidden();
});

test("without a seed in the address every visit gets a different map", async ({
  page,
}) => {
  await page.goto("/");
  await ready(page);
  const first = await page.locator("#ng-seed").inputValue();
  expect(first).toMatch(/^\d+$/);
  expect(first).not.toBe("2028");
  // Starting a game writes its seed into the address (shareable link), so a plain reload
  // keeps the map; a visit without a seed must not.
  await page.goto("/");
  await ready(page);
  expect(await page.locator("#ng-seed").inputValue()).not.toBe(first);
});

test("queue a building, end the turn, see it in the log and on the next turn", async ({
  page,
}) => {
  await page.goto(START);
  await ready(page);
  await queueBuildNextToBase(page, /Solar array/);
  await expect(page.locator("#panel-orders li")).toHaveCount(1);
  await page.locator("#end-turn").click();
  await expect(page.locator("#turn-label")).toHaveText("Turn 2");
  await expect(page.locator("#panel-log")).toContainText(
    "began building Solar array",
  );
  await expect(page.locator("#panel-orders li")).toHaveCount(0);
});

test("the language switch changes text but never the game state", async ({
  page,
}) => {
  await page.goto(START);
  await ready(page);
  await page.locator("#end-turn").click();
  await expect(page.locator("#turn-label")).toHaveText("Turn 2");
  await page.selectOption("#lang", "it");
  await expect(page.locator("#turn-label")).toHaveText("Turno 2");
  await expect(page.locator("#end-turn")).toHaveText("Termina turno");
  await expect(page.locator("html")).toHaveAttribute("lang", "it");
  await page.selectOption("#lang", "en");
  await expect(page.locator("#turn-label")).toHaveText("Turn 2");
});

test("the autosave resumes the game after a reload", async ({ page }) => {
  await page.goto(START);
  await ready(page);
  await page.locator("#end-turn").click();
  await expect(page.locator("#turn-label")).toHaveText("Turn 2");
  await page.locator("#end-turn").click();
  await expect(page.locator("#turn-label")).toHaveText("Turn 3");
  // The turn label updates before the autosave transaction finishes.
  await expect(page.locator("#end-turn")).toBeEnabled();
  await page.reload();
  await ready(page);
  expect(await turn(page)).toBe(3);
});

test("save and continue work from the menu", async ({ page }) => {
  await page.goto(START);
  await ready(page);
  await page.locator("#end-turn").click();
  await expect(page.locator("#turn-label")).toHaveText("Turn 2");
  await page.locator("#btn-save").click();
  await expect(page.locator("#banner")).toHaveText(/saved/i);
  await page.locator("#end-turn").click();
  await expect(page.locator("#turn-label")).toHaveText("Turn 3");
  await expect(page.locator("#end-turn")).toBeEnabled();
  // Continue restores the autosave, which was refreshed by the last resolved turn.
  await page.locator("#btn-continue").click();
  await expect(page.locator("#banner")).toHaveText(/loaded/i);
  expect(await turn(page)).toBe(3);
});

for (const { incompatibility, protocol, message } of [
  {
    incompatibility: "protocol",
    protocol: PROTOCOL_VERSION - 1,
    message: /incompatible protocol version/i,
  },
  {
    incompatibility: "rules",
    protocol: PROTOCOL_VERSION,
    message: /other rules/i,
  },
]) {
  test(`an incompatible save reports the ${incompatibility} version mismatch`, async ({
    page,
  }) => {
    await page.goto(START);
    await ready(page);
    await page.setInputFiles("#import-file", {
      name: "old-save.json",
      mimeType: "application/json",
      buffer: Buffer.from(
        JSON.stringify({
          protocol_version: protocol,
          game: "ad2028-save 1\nsetup 1 24 2 0 0 0 0 0 0 0 0\nhash 1",
        }),
      ),
    });
    await expect(page.locator("#banner")).toHaveText(message);
    await expect(page.locator("#turn-label")).toHaveText("Turn 1");
  });
}

test("the 3D orbit view opens lazily and closes", async ({ page }) => {
  await page.goto(START);
  await ready(page);
  const chunks: string[] = [];
  page.on("request", (r) => /orbit-view/.test(r.url()) && chunks.push(r.url()));
  expect(chunks).toEqual([]);
  await page.getByRole("button", { name: "Open 3D orbit view" }).click();
  await expect(page.locator("#orbit-dialog")).toBeVisible();
  await expect(
    page.locator("#orbit-canvas canvas, #orbit-note:not(:empty)").first(),
  ).toBeVisible({
    timeout: 15_000,
  });
  expect(chunks.length).toBeGreaterThan(0);
  await page.getByRole("button", { name: "Close orbit view" }).click();
  await expect(page.locator("#orbit-dialog")).toBeHidden();
});

test("the new game dialog starts a different game", async ({ page }) => {
  await page.goto(START);
  await ready(page);
  await page.locator("#btn-new").click();
  await page.locator("#ng-seed").fill("77");
  await page.locator("#ng-opponents").fill("1");
  await page.selectOption("#ng-superpower", "india");
  await page.locator("#ng-start").click();
  await expect(page.locator("#new-game-dialog")).toBeHidden();
  await expect(page.locator("#panel-rivals li")).toHaveCount(1);
  await expect(page.locator("#panel-colony")).toContainText("India");
  await page.locator("#btn-new").click();
  await page.locator("#ng-seed").fill("not a number");
  await page.locator("#ng-start").click();
  await expect(page.locator("#ng-error")).toBeVisible();
});

test("the tutorial lists eight lessons in teaching order", async ({ page }) => {
  await page.goto(START);
  await ready(page);
  await page.locator("#btn-tutorial").click();
  const lessons = page.locator("#tutorial-list button");
  await expect(lessons).toHaveCount(9);
  await expect(lessons.first()).toContainText("1. Reading the screen");
  await expect(lessons.first()).toContainText("A guided tour");
  await expect(lessons.last()).toContainText("9. Colonising Titan");
});

test('the screen tour explains each part, needs only "Got it" and leads to the next lesson', async ({
  page,
}) => {
  await page.goto(START);
  await ready(page);
  await page.locator("#btn-tutorial").click();
  await page.getByRole("button", { name: /Reading the screen/ }).click();
  const card = page.locator("#tutorial");
  await expect(card).toContainText("Lesson: Reading the screen");
  await expect(card).toContainText("Step 1 of 8");
  await expect(card).toContainText("Why it matters:");
  await expect(card.locator("progress")).toHaveAttribute("max", "8");
  for (let i = 1; i <= 8; i++) {
    await expect(card).toContainText(`Step ${i} of 8`);
    await card.getByRole("button", { name: "Got it, continue" }).click();
  }
  await expect(card).toContainText("Lesson complete.");
  await card.getByRole("button", { name: /Next lesson: First steps/ }).click();
  await expect(card).toContainText("Lesson: First steps");
  await expect(card).toContainText("Step 1 of 4");
  // The finished lesson is marked in the list.
  await page.locator("#btn-tutorial").click();
  await expect(page.locator("#tutorial-list button").first()).toContainText(
    "Completed",
  );
});

test("a lesson with actions gives a hint on request and completes", async ({
  page,
}) => {
  await page.goto(START);
  await ready(page);
  await page.locator("#btn-tutorial").click();
  await page.getByRole("button", { name: /First steps/ }).click();
  const card = page.locator("#tutorial");
  await expect(card).toContainText("Step 1 of 4");
  await expect(card.locator(".tutorial-hint")).toHaveCount(0);
  await card.getByRole("button", { name: "Show a hint" }).click();
  await expect(card.locator(".tutorial-hint")).toContainText(
    "highlighted Build panel",
  );
  await card.getByRole("button", { name: "Hide the hint" }).click();
  await expect(card.locator(".tutorial-hint")).toHaveCount(0);
  await queueBuildNextToBase(page, /Solar array/);
  await expect(card).toContainText("Step 3 of 4");
  await page.locator("#end-turn").click();
  await expect(card).toContainText("Step 4 of 4", { timeout: 15_000 });
  await card.getByRole("button", { name: "Got it, continue" }).click();
  await expect(card).toContainText("Lesson complete.");
  await card.getByRole("button", { name: "Leave the lesson" }).click();
  await expect(card).toBeHidden();
});

test("a first visit offers the tour once, and the tour can be driven from the keyboard", async ({
  page,
}) => {
  await page.goto(START);
  await ready(page);
  const offer = page.locator("#tutorial-offer");
  await expect(offer).toBeVisible();
  await expect(offer).toContainText("New here?");
  await page.reload();
  await ready(page);
  await expect(offer).toBeHidden();
  // From the help dialog the lessons stay reachable.
  await page.keyboard.press("?");
  await page.locator("#help-tutorial").click();
  await expect(page.locator("#tutorial-list button")).toHaveCount(9);
  await page.getByRole("button", { name: /Reading the screen/ }).click();
  const card = page.locator("#tutorial");
  // Keyboard only: the card is rebuilt at every step, so focus must stay on its button.
  await page
    .locator("#tutorial button", { hasText: "Got it, continue" })
    .focus();
  for (let i = 1; i <= 8; i++) {
    await expect(card).toContainText(`Step ${i} of 8`);
    await expect(page.locator("#tutorial-live")).toContainText(/\S/);
    await page.keyboard.press("Enter");
  }
  await expect(card).toContainText("Lesson complete.");
  await expect(page.locator("#tutorial :focus")).toHaveCount(1);
});

test("the first-run offer starts the tour", async ({ page }) => {
  await page.goto(START);
  await ready(page);
  await page
    .locator("#tutorial-offer")
    .getByRole("button", { name: "Start the tour" })
    .click();
  await expect(page.locator("#tutorial-offer")).toBeHidden();
  await expect(page.locator("#tutorial")).toContainText(
    "Lesson: Reading the screen",
  );
});

test("undo and redo walk through the queued orders, also with the keyboard", async ({
  page,
}) => {
  await page.goto(START);
  await ready(page);
  await queueBuildNextToBase(page, /Solar array/);
  await expect(page.locator("#panel-orders li")).toHaveCount(1);
  await page.locator("#undo-order").click();
  await expect(page.locator("#panel-orders li")).toHaveCount(0);
  await expect(page.locator("#redo-order")).toBeEnabled();
  await page.locator("#redo-order").click();
  await expect(page.locator("#panel-orders li")).toHaveCount(1);
  await page.locator("#map").focus();
  await page.keyboard.press("Control+z");
  await expect(page.locator("#panel-orders li")).toHaveCount(0);
  await page.keyboard.press("Control+y");
  await expect(page.locator("#panel-orders li")).toHaveCount(1);
  await page.keyboard.press("Control+Enter");
  await expect(page.locator("#turn-label")).toHaveText("Turn 2", {
    timeout: 15_000,
  });
  await expect(page.locator("#panel-log .summary")).toContainText("building");
});

test("settings persist and the help dialog opens with the question mark", async ({
  page,
}) => {
  await page.goto(START);
  await ready(page);
  await page.locator("#btn-settings").click();
  await page.locator("#set-scale").fill("120");
  await page.locator("#set-sound").check();
  await page.locator("#settings-close").click();
  expect(
    await page.evaluate(() => document.documentElement.style.fontSize),
  ).toBe("120%");
  await page.reload();
  await ready(page);
  expect(
    await page.evaluate(() => document.documentElement.style.fontSize),
  ).toBe("120%");
  await page.keyboard.press("?");
  await expect(page.locator("#help-dialog")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator("#help-dialog")).toBeHidden();
});

async function cursor(page: Page): Promise<{ q: number; r: number }> {
  const text =
    (await page.locator("#panel-hex p", { hasText: /^Hex / }).textContent()) ??
    "";
  const m = /Hex (-?\d+), (-?\d+)/.exec(text);
  if (!m) throw new Error(`no hex coordinates in "${text}"`);
  return { q: Number(m[1]), r: Number(m[2]) };
}

const mapPixels = async (page: Page): Promise<string> => {
  const image = await page.evaluate(
    () =>
      document.querySelector<HTMLCanvasElement>("#map canvas")?.toDataURL() ??
      "",
  );
  return createHash("sha256").update(image).digest("hex");
};

test("starting on Mars loads its terrain atlas and the shared texture setting controls it", async ({
  page,
}) => {
  await page.goto(START);
  await ready(page);
  await page.locator("#btn-new").click();
  await page.locator("#ng-seed").fill("2028");
  await page.locator("#ng-radius").fill("18");
  await page.locator("#ng-mode").selectOption("mars_scenario");
  const atlas = page.waitForResponse(MARS_ATLAS);
  await page.locator("#ng-start").click();
  await expect(page.locator("#new-game-dialog")).toBeHidden();
  await waitForMapImages(page, [(await atlas).url()]);
  const textured = await mapPixels(page);
  await page.locator("#btn-settings").click();
  await page.locator("#set-terrain-textures").uncheck();
  await page.locator("#settings-close").click();
  await expect.poll(() => mapPixels(page)).not.toBe(textured);
});

async function waitForMapImages(page: Page, urls: string[]): Promise<void> {
  await page.evaluate(async (urls) => {
    await Promise.all(
      urls.map(async (url) => {
        const image = new Image();
        image.src = url;
        await image.decode();
      }),
    );
  }, urls);
  await waitForMapFrame(page);
}

async function waitForMapFrame(page: Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  );
}

test("the map view rotates with Q, E and the buttons, and the arrow keys follow the screen", async ({
  page,
}) => {
  const atlases = Promise.all(
    [LUNAR_ATLAS, BUILDING_ATLAS].map((url) => page.waitForResponse(url)),
  );
  await page.goto(START);
  await ready(page);
  await waitForMapImages(page, (await atlases).map((response) => response.url()));
  await page.locator("#map").focus();
  await page.keyboard.press("ArrowRight");
  const a = await cursor(page);
  await page.keyboard.press("ArrowLeft");
  const start = await cursor(page);
  expect(a.q - start.q).toBe(1); // unrotated: right is +q

  await waitForMapFrame(page);
  const before = await mapPixels(page);
  await page.keyboard.press("e");
  await expect.poll(() => mapPixels(page)).not.toBe(before);
  // Half a turn (three steps in all): screen-right is now -q.
  await page.getByRole("button", { name: "Rotate the map clockwise" }).click();
  await page.keyboard.press("e");
  await page.locator("#map").focus();
  await page.keyboard.press("ArrowRight");
  const turned = await cursor(page);
  expect(turned.q - start.q).toBe(-1);
  // Move the cursor back (screen-left now is +q), then turn counter-clockwise the same way.
  await page.keyboard.press("ArrowLeft");
  expect(await cursor(page)).toEqual(start);
  for (let i = 0; i < 3; i++) await page.keyboard.press("q");
  await expect.poll(() => mapPixels(page)).toBe(before);
});

test("the flat top-down view is a setting, remembered across reloads", async ({
  page,
}) => {
  await page.goto(START);
  await ready(page);
  await page.waitForTimeout(500);
  const oblique = await mapPixels(page);
  await page.locator("#btn-settings").click();
  await expect(page.locator("#set-perspective")).toBeChecked();
  await page.locator("#set-perspective").uncheck();
  await page.locator("#settings-close").click();
  await expect.poll(() => mapPixels(page)).not.toBe(oblique);
  await page.reload();
  await ready(page);
  await page.locator("#btn-settings").click();
  await expect(page.locator("#set-perspective")).not.toBeChecked();
  await expect(page.locator("#set-grid")).toBeChecked();
});

test("lunar textures draw after loading and can be turned off for comparison", async ({
  page,
}) => {
  let releaseAtlas = () => {};
  const atlasGate = new Promise<void>((resolve) => {
    releaseAtlas = resolve;
  });
  await page.route(
    LUNAR_ATLAS,
    async (route) => {
      await atlasGate;
      await route.continue();
    },
    { times: 1 },
  );
  try {
    const requested = page.waitForRequest(LUNAR_ATLAS);
    const buildings = page.waitForResponse(BUILDING_ATLAS);
    await page.goto(START, { waitUntil: "domcontentloaded" });
    await Promise.all([ready(page), requested]);
    await waitForMapImages(page, [(await buildings).url()]);
    const plain = await mapPixels(page);
    releaseAtlas();
    await expect.poll(() => mapPixels(page)).not.toBe(plain);

    await page.locator("#btn-settings").click();
    const textures = page.locator("#set-terrain-textures");
    await expect(textures).toBeChecked();
    await textures.uncheck();
    await page.locator("#settings-close").click();
    await expect.poll(() => mapPixels(page)).toBe(plain);

    await page.reload();
    await ready(page);
    await page.locator("#btn-settings").click();
    await expect(textures).not.toBeChecked();
  } finally {
    releaseAtlas();
  }
});
