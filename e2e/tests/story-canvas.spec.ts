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
    const btn = page.locator("#btn-theme");
    await expect(page.locator("body")).toHaveAttribute("data-theme", "stage");
    await expect(btn).toHaveText("Stage");

    await btn.click();
    await expect(page.locator("body")).toHaveAttribute("data-theme", "paper");
    await expect(btn).toHaveText("Paper");

    await btn.click();
    await expect(page.locator("body")).toHaveAttribute("data-theme", "dusk");
    await expect(btn).toHaveText("Dusk");
  });

  test("present mode shows the HUD", async ({ page }) => {
    await page.goto("/");
    await page.locator("#mode-present").click();
    await expect(page.locator("body")).toHaveClass(/present/);
    await expect(page.locator("#present-hud")).toBeVisible();
  });
});
