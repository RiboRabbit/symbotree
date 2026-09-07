import { expect, test } from "@playwright/test";

test.describe("Carbn Console", () => {
  test("loads search chrome without cluster credentials", async ({ page }) => {
    await page.goto("/");
    await expect(page).toHaveTitle("Carbn Console");
    await expect(page.locator("#tab-search")).toBeVisible();
    await expect(page.locator("#tab-query")).toBeVisible();
    await expect(page.locator("#tab-history")).toBeVisible();
    await expect(page.locator("#search-value")).toBeVisible();
    await expect(page.locator("#theme-toggle")).toBeVisible();
    await expect(page.locator("#health-pill")).toBeVisible();
  });

  test("theme menu applies Paper and Night palettes", async ({ page }) => {
    await page.goto("/");
    const toggle = page.locator("#theme-toggle");
    await expect(toggle).toBeVisible();
    await toggle.click();
    const menu = page.locator("#theme-menu");
    await expect(menu).toBeVisible();
    await expect(menu.locator("[data-theme-pick]")).toHaveCount(8);

    await menu.locator('[data-theme-pick="light:paper"]').click();
    await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
    await expect(page.locator("html")).toHaveAttribute("data-palette", "paper");
    await expect(toggle).toHaveText("Paper");

    await toggle.click();
    await menu.locator('[data-theme-pick="dark:night"]').click();
    await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
    await expect(page.locator("html")).toHaveAttribute("data-palette", "night");
    await expect(toggle).toHaveText("Night");
  });

  test("custom query demo table renders a result grid", async ({ page }) => {
    await page.goto("/");
    await page.locator("#tab-query").click();
    await expect(page.locator("#panel-query")).toBeVisible();
    await page.locator("#cq-demo-table").click();
    await expect(page.locator("#cq-results .result-table")).toBeVisible();
    await expect(page.locator("#cq-status")).toContainText("Demo table");
  });
});
