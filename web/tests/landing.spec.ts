import { expect, test, type Page } from "@playwright/test";

// The landing page and main menu. Rendezvous's sign-in endpoints and GitHub's
// API are faked with page.route, so no server or network is needed.

function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("console", (msg) => {
    if (msg.type() === "error") errors.push(msg.text());
  });
  page.on("pageerror", (err) => errors.push(err.message));
  return errors;
}

async function fakeGitHub(page: Page) {
  let polls = 0;
  await page.route("http://rendezvous.test/auth/device", (route) =>
    route.fulfill({
      json: {
        device_code: "dc1",
        user_code: "WXYZ-1234",
        verification_uri: "https://github.com/login/device",
        expires_in: 900,
        interval: 1,
      },
      headers: { "access-control-allow-origin": "*" },
    }),
  );
  await page.route("http://rendezvous.test/auth/token", (route) => {
    polls += 1;
    return route.fulfill({
      json: polls < 2 ? { error: "authorization_pending" } : { access_token: "gho_test" },
      headers: { "access-control-allow-origin": "*" },
    });
  });
  await page.route("https://api.github.com/user", (route) =>
    route.request().headers().authorization === "Bearer gho_test"
      ? route.fulfill({
          json: { login: "octocat", id: 583231, name: "Mona", avatar_url: "data:image/gif;base64,R0lGODlhAQABAAAAACw=" },
          headers: { "access-control-allow-origin": "*" },
        })
      : route.fulfill({ status: 401, headers: { "access-control-allow-origin": "*" } }),
  );
}

test("landing page: title, description, and a guest reaches the main menu", async ({ page }) => {
  const errors = watchErrors(page);
  await page.goto("/");
  await expect(page.locator("h1")).toHaveText("Phoenix Rising");
  await expect(page.locator(".blurb")).toContainText("flight game");
  await expect(page.locator("#sign-in")).toBeVisible();

  await page.click("#guest");
  await expect(page.locator("#greeting")).toHaveText("Welcome, cadet");
  await expect(page.locator("#training")).toBeEnabled();
  for (const name of ["Campaign", "Multiplayer", "Settings"]) {
    await expect(page.getByRole("button", { name: new RegExp(name) })).toBeDisabled();
  }
  await expect(page.locator("#training")).toHaveAttribute("href", "play.html");
  expect(errors, errors.join("\n")).toEqual([]);
});

test("GitHub sign-in shows the code, then greets the pilot, and welcomes them back next time", async ({ context }) => {
  const page = await context.newPage();
  const errors = watchErrors(page);
  await fakeGitHub(page);
  await page.goto("/");
  await page.click("summary");
  await page.fill("#rendezvous-url", "ws://rendezvous.test");
  await page.click("#sign-in");
  await expect(page.locator("#user-code")).toHaveText("WXYZ-1234");
  await expect(page.locator("#greeting")).toHaveText("Welcome, cadet", { timeout: 10_000 });
  await expect(page.locator("#pilot-name")).toContainText("Mona");

  // Same tab, reloaded: the same visit.
  await page.reload();
  await expect(page.locator("#greeting")).toHaveText("Welcome, cadet");
  expect(errors, errors.join("\n")).toEqual([]);

  // A new tab is a new visit.
  const later = await context.newPage();
  await fakeGitHub(later);
  await later.goto("/");
  await expect(later.locator("#greeting")).toHaveText("Welcome back, cadet");

  await later.click("#sign-out");
  await expect(later.locator("#sign-in")).toBeVisible();
});

test("an unreachable sign-in server says so and leaves the guest option", async ({ page }) => {
  await page.route("http://nowhere.test/**", (route) => route.abort());
  await page.goto("/");
  await page.click("summary");
  await page.fill("#rendezvous-url", "ws://nowhere.test");
  await page.click("#sign-in");
  await expect(page.locator("#sign-in-error")).toContainText("Can't reach the sign-in server");
  await expect(page.locator("#guest")).toBeVisible();
});
