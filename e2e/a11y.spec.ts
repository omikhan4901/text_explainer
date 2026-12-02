import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

async function expectAccessible(page: Page) {
  const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"]).analyze();
  expect(results.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`)).toEqual([]);
}

for (const demo of [
  "passage",
  "passage&tab=explain",
  "passage&offline=1",
  "check&tab=explain",
  "word",
  "word&tab=dictionary",
  "word&tab=explain",
  "word_offline",
  "word_offline&tab=explain",
  "no_model",
  "no_selection",
  "loading&tab=explain",
  "error&tab=explain",
  "passage&tab=explain&lang=bn",
  "passage&tab=explain&lang=th",
]) {
  test(`reading card (${demo}) is accessible`, async ({ page }) => {
    await page.goto(`/popup.html?demo=${demo}`);
    await expect(page.getByRole("dialog")).toBeVisible();
    await page.waitForTimeout(demo.includes("explain") || demo.includes("offline=1") ? 2500 : 700);
    await expectAccessible(page);
  });
}

for (const p of ["home", "words", "words&tab=history", "sources", "model", "reading", "shortcuts", "about"]) {
  test(`main window: ${p} is accessible`, async ({ page }) => {
    await page.goto(`/index.html?state=ready&page=${p}`);
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await expectAccessible(page);
  });
}

test("look up box is accessible", async ({ page }) => {
  await page.goto("/lookup.html");
  await expect(page.getByRole("search")).toBeVisible();
  await expectAccessible(page);
  // With its message for an empty look-up.
  await page.keyboard.press("Enter");
  await expect(page.getByRole("alert")).toBeVisible();
  await expectAccessible(page);
});

test("first run is accessible", async ({ page }) => {
  await page.goto("/index.html");
  await expectAccessible(page);
  await page.getByRole("button", { name: "Get started" }).click();
  await expectAccessible(page);
});

test("reading card translating, with the language search open, is accessible", async ({ page }) => {
  await page.goto("/popup.html?demo=passage&tab=explain&lang=bn");
  await page.getByRole("radio", { name: "Translate" }).click({ timeout: 5000 });
  await page.getByText(/ভাড়াটিয়াকে/).waitFor({ timeout: 5000 });
  await expectAccessible(page);
  await page.getByRole("button", { name: /Translating into Bangla/ }).click();
  await page.getByRole("combobox", { name: "Search languages" }).waitFor();
  await expectAccessible(page);
});

for (const update of ["downloading", "failed"]) {
  test(`update progress (${update}) is accessible`, async ({ page }) => {
    await page.goto(`/index.html?state=ready&update=${update}`);
    await expect(page.getByRole("dialog")).toBeVisible();
    await expectAccessible(page);
  });
}

test("what's new is accessible", async ({ page }) => {
  await page.goto("/index.html?state=ready&whatsnew=1");
  await expect(page.getByRole("dialog", { name: "What's new" })).toBeVisible();
  await expectAccessible(page);
});

for (const store of ["ended", "trial"]) {
  test(`store version (${store}) is accessible`, async ({ page }) => {
    await page.goto(`/index.html?state=ready&page=about&store=${store}`);
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await expectAccessible(page);
  });
}
