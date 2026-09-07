import { expect, test } from "@playwright/test";

test.describe("Story Canvas", () => {
  test("loads the empty stage", async ({ page }) => {
    await page.goto("/");
    await expect(page).toHaveTitle(/Story Canvas/);
    await expect(page.locator("#paper")).toBeVisible();
    await expect(page.locator("#btn-theme")).toBeVisible();
    await expect(page.locator("#mode-edit")).toBeVisible();
    await expect(page.locator("#mode-present")).toBeVisible();
  });

  test("theme button cycles stage, paper, and dusk", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("body")).not.toHaveClass(/is-boot/);
    const btn = page.locator("#btn-theme");
    const seen = new Set<string>();
    for (let i = 0; i < 3; i++) {
      const theme = await page.locator("body").getAttribute("data-theme");
      expect(theme).toMatch(/^(stage|paper|dusk)$/);
      seen.add(theme || "");
      await expect(btn).toHaveText(new RegExp(`^${theme}$`, "i"));
      await btn.click();
    }
    expect(seen).toEqual(new Set(["stage", "paper", "dusk"]));
  });

  test("present mode shows the HUD", async ({ page }) => {
    await page.goto("/");
    await page.locator("#mode-present").click();
    await expect(page.locator("body")).toHaveClass(/present/);
    await expect(page.locator("#present-hud")).toBeVisible();
  });
});
