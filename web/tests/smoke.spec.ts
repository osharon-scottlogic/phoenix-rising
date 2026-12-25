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

test("the menu lists the scenarios and the tunnel maze starts", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (msg) => {
    if (msg.type() === "error") errors.push(msg.text());
  });
  page.on("pageerror", (err) => errors.push(err.message));

  await page.goto("/");
  await expect(page.locator("#menu")).toBeVisible({ timeout: 90_000 });
  const options = page.locator('#scenarios input[name="scenario"]');
  await expect(options).toHaveCount(2);
  await expect(page.locator('#scenarios input[value="first-flight"]')).toBeChecked();

  await page.check('#scenarios input[value="hollow-core"]');
  await page.click("#start");
  // The maze is built, then the flight starts on its own.
  await expect(page.locator("#menu")).toBeHidden({ timeout: 45_000 });
  await expect(page.locator("#loading")).toBeHidden({ timeout: 45_000 });
  await page.waitForTimeout(1500);
  const shot = await page.locator("#phoenix").screenshot();
  expect(shot.byteLength).toBeGreaterThan(10_000);

  expect(errors, errors.join("\n")).toEqual([]);
});
