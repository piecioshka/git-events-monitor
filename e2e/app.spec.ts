import { expect, test, type Page } from "@playwright/test";

const ROUTES = ["/#/", "/#/events", "/#/ssh", "/#/settings"];

async function openSettings(page: Page): Promise<void> {
  await page.goto("/#/settings");
  await expect(page.locator(".settings-view")).toBeVisible();
}

test("starts with the list of repositories", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".topbar-title")).toHaveText("Git Events Monitor");
  await expect(page.locator("h1")).toHaveCount(1);
  await expect(page.locator(".list-body")).toBeVisible();
});

test("the top bar is 40 px high and shows the version on every page", async ({
  page,
}) => {
  for (const route of ROUTES) {
    await page.goto(route);
    const topbar = page.locator(".topbar");
    await expect(topbar).toBeVisible();
    const box = await topbar.boundingBox();
    expect(box?.height, route).toBe(40);
    expect(box?.y, route).toBe(0);
    await expect(topbar.locator(".topbar-version"), route).toHaveText(
      /^v\d+\.\d+\.\d+$/,
    );
  }
});

test("the version sits right after the app name, on the left", async ({
  page,
}) => {
  // The wide window mode has labels in the bar; the narrow one is the tightest.
  for (const width of [540, 900]) {
    await page.setViewportSize({ width, height: 760 });
    for (const route of ROUTES) {
      await page.goto(route);
      const name = await page.locator(".topbar-title").boundingBox();
      const version = await page.locator("#app-version").boundingBox();
      const actions = await page.locator(".topbar-actions").boundingBox();
      if (!name || !version || !actions) {
        throw new Error(`top bar is incomplete on ${route}`);
      }
      const where = `${route} at ${width} px`;
      const gap = version.x - (name.x + name.width);
      expect(gap, where).toBeGreaterThanOrEqual(4);
      expect(gap, where).toBeLessThanOrEqual(12);
      expect(version.x + version.width, where).toBeLessThan(width / 2);
      expect(version.x + version.width, where).toBeLessThan(actions.x);
      await expect(
        page.locator(".topbar-actions .topbar-version"),
        where,
      ).toHaveCount(0);
    }
  }
});

test("centers everything in the top bar vertically", async ({ page }) => {
  for (const width of [540, 900]) {
    await page.setViewportSize({ width, height: 760 });
    for (const route of ROUTES) {
      await page.goto(route);
      await expect(page.locator(".topbar")).toBeVisible();
      const offsets = await page.evaluate(() => {
        const bar = document.querySelector(".topbar");
        if (!bar) {
          return [];
        }
        const frame = bar.getBoundingClientRect();
        const middle = frame.top + frame.height / 2;
        // Logo, name, version, refresh, navigation, and what the buttons hold.
        const selector =
          ".topbar > :not(.topbar-actions), .topbar-actions > *, .topbar .icon, .topbar .topbar-label";
        return [...bar.querySelectorAll(selector)]
          .map((element) => ({ element, box: element.getBoundingClientRect() }))
          .filter(({ box }) => box.width > 0 && box.height > 0)
          .map(({ element, box }) => ({
            name:
              element.id || element.getAttribute("class") || element.tagName,
            offset: Math.abs(box.top + box.height / 2 - middle),
          }));
      });
      expect(offsets.length).toBeGreaterThan(8);
      for (const { name, offset } of offsets) {
        expect(
          offset,
          `${name} is off the middle of the top bar on ${route} at ${width} px`,
        ).toBeLessThanOrEqual(1);
      }
    }
  }
});

test("settings end with Data, Uninstall and About", async ({ page }) => {
  await openSettings(page);
  const headings = await page.locator(".settings-heading").allTextContents();
  expect(headings.slice(-3)).toEqual(["Data", "Uninstall", "About"]);
  await expect(page.locator(".view-title")).toHaveText("Settings");
});

test("Data lists the places on the disk with Show in Finder", async ({
  page,
}) => {
  await openSettings(page);
  const rows = page.locator(".location-item");
  await expect(rows).toHaveCount(5);
  const paths = await page.locator(".location-path").allTextContents();
  expect(paths[0]).toBe("/Applications/Git Events Monitor.app");
  for (const path of paths.slice(1)) {
    expect(path).toMatch(/^~\/Library\//);
  }
  await expect(rows.locator(".location-reveal")).toHaveText(
    Array.from({ length: 5 }, () => "Show in Finder"),
  );
  const body = page.locator(".settings-body");
  const overflow = await body.evaluate(
    (node) => node.scrollWidth - node.clientWidth,
  );
  expect(overflow).toBe(0);
});

test("Show in Finder passes a listed path and refuses any other", async ({
  page,
}) => {
  await openSettings(page);
  await page.locator(".location-reveal").first().click();
  const revealed = await page.evaluate(() => window.mockBackend.revealed);
  expect(revealed).toEqual(["/Applications/Git Events Monitor.app"]);
  const refusal = await page.evaluate(() =>
    window.mockBackend.backend.revealLocation("/etc/passwd").then(
      () => "revealed",
      (error: unknown) => String(error),
    ),
  );
  expect(refusal).toContain("unknown location");
});

test("Uninstall is a red outlined button that refuses outside the installed app", async ({
  page,
}) => {
  await openSettings(page);
  const button = page.locator(".uninstall-actions .button-danger");
  await expect(button).toHaveText("Uninstall…");
  const error = page.locator(".uninstall-actions + .settings-error");
  await expect(error).toBeHidden();
  await button.click();
  await expect(error).toContainText("only in the installed app");
  await expect(button).toBeEnabled();
});

test("About shows the version from the top bar and the build", async ({
  page,
}) => {
  await openSettings(page);
  const values = page.locator(".about-value");
  await expect(values.nth(0)).toHaveText(/^v\d+\.\d+\.\d+$/);
  await expect(values.nth(0)).toHaveText(
    await page.locator(".topbar-version").innerText(),
  );
  await expect(values.nth(1)).toHaveText(
    /^[0-9a-f]{7} \(\d{4}-\d{2}-\d{2} \d{2}:\d{2}\)$/,
  );
});

test("Refresh keeps its verb, is disabled and spins while checking", async ({
  page,
}) => {
  await page.goto("/?mock=checking");
  const busy = page.locator(".check-button");
  await expect(busy).toBeDisabled();
  await expect(busy).toHaveAttribute("aria-busy", "true");
  await expect(busy).toHaveAttribute("aria-label", "Refreshing…");
  await expect(busy).toHaveClass(/is-spinning/);

  await page.goto("/");
  const idle = page.locator(".check-button");
  await expect(idle).toBeEnabled();
  await expect(idle).toHaveAttribute("aria-busy", "false");
  await expect(idle).toHaveAttribute("aria-label", "Refresh");
});

test("Tab does not move the focus", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".topbar")).toBeVisible();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  const focused = await page.evaluate(
    () => document.activeElement === document.body,
  );
  expect(focused).toBe(true);
});
