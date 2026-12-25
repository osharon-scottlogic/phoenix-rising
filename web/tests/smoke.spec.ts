import { expect, test } from "@playwright/test";

test("page loads, canvas renders, no console errors", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (msg) => {
    if (msg.type() === "error") errors.push(msg.text());
  });
  page.on("pageerror", (err) => errors.push(err.message));

  await page.goto("/");
  // Terrain generation finishes and Rust reports the menu state.
  await expect(page.locator("#menu")).toBeVisible({ timeout: 90_000 });

  await page.click("#start");
  // Software WebGL on CI runners draws only a few frames a second, so the
  // round trip (command -> Rust state change -> event) can take a while.
  await expect(page.locator("#menu")).toBeHidden({ timeout: 45_000 });
  // Let a few frames render, then check the canvas has a real size and
  // isn't a single flat colour.
  await page.waitForTimeout(1500);
  const box = await page.locator("#phoenix").boundingBox();
  expect(box?.width).toBeGreaterThan(100);
  expect(box?.height).toBeGreaterThan(100);
  const shot = await page.locator("#phoenix").screenshot();
  expect(shot.byteLength).toBeGreaterThan(10_000);

  expect(errors, errors.join("\n")).toEqual([]);
});
