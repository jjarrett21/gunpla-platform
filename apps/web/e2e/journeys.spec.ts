import { expect, test, type Page, type TestInfo } from "@playwright/test";

function runsOnProject(journeyId: number, projectName: string): boolean {
  if (projectName === "phone") return true;
  return journeyId === 1 || journeyId === 4;
}

function skipIfWrongProject(testInfo: TestInfo, journeyId: number) {
  test.skip(
    !runsOnProject(journeyId, testInfo.project.name),
    `Journey ${journeyId} runs on phone only (except 1 and 4 also on desktop)`,
  );
}

function skipIfNoPublishedBuild(reason: string) {
  test.skip(process.env.E2E_MANUAL === "0", reason);
}

async function artifact(
  page: Page,
  testInfo: TestInfo,
  beat: string,
  slug: string,
) {
  const project = testInfo.project.name;
  await page.screenshot({
    path: `e2e/artifacts/${project}-${beat}-${slug}.png`,
  });
}

async function openHomeForSearch(page: Page) {
  if (process.env.E2E_MANUAL === "0") {
    await page.goto("/?manual=0");
    await expect(
      page.getByRole("button", { name: "Manual ready" }),
    ).toHaveAttribute("aria-pressed", "false");
  } else {
    await page.goto("/");
  }
}

function searchInput(page: Page) {
  return page.getByRole("searchbox", { name: "Search kits" });
}

async function fillSearch(page: Page, query: string) {
  await openHomeForSearch(page);
  await searchInput(page).fill(query);
}

async function firstFourCardTexts(page: Page): Promise<string[]> {
  const cards = page.getByTestId("kit-card");
  await expect
    .poll(async () => cards.count(), { timeout: 10_000 })
    .toBeGreaterThan(0);
  const count = Math.min(await cards.count(), 4);
  const texts: string[] = [];
  for (let i = 0; i < count; i++) {
    texts.push(await cards.nth(i).innerText());
  }
  return texts;
}

function anyCardMatches(texts: string[], pattern: RegExp): boolean {
  return texts.some((t) => pattern.test(t));
}

async function expectTopFourWithin(
  page: Page,
  pattern: RegExp,
  timeoutMs: number,
) {
  await expect
    .poll(
      async () => {
        const texts = await firstFourCardTexts(page);
        return anyCardMatches(texts, pattern);
      },
      { timeout: timeoutMs },
    )
    .toBe(true);
}

async function expectSearchQuality(
  page: Page,
  q: string,
  pattern: RegExp,
  timeoutMs = 10_000,
) {
  const deadline = Date.now() + timeoutMs;
  let texts: string[] = [];
  while (Date.now() < deadline) {
    const cards = page.getByTestId("kit-card");
    const count = Math.min(await cards.count(), 4);
    if (count > 0) {
      texts = [];
      for (let i = 0; i < count; i++) {
        texts.push(await cards.nth(i).innerText());
      }
      if (anyCardMatches(texts, pattern)) {
        return;
      }
    }
    await page.waitForTimeout(100);
  }
  throw new Error(`query "${q}" — first 4 cards: ${JSON.stringify(texts)}`);
}

test.describe("UX journeys", () => {
  test("01 wing zero — search, kit page, start build", async ({
    page,
  }, testInfo) => {
    skipIfWrongProject(testInfo, 1);
    skipIfNoPublishedBuild(
      "Requires a published step-by-step build; run without E2E_MANUAL=0 against the live site",
    );

    await openHomeForSearch(page);
    await artifact(page, testInfo, "01", "home");

    const search = searchInput(page);
    await search.fill("wing zero");
    await artifact(page, testInfo, "02", "search-wing-zero");

    await expectTopFourWithin(page, /wing gundam zero/i, 1_000);

    const card = page
      .getByTestId("kit-card")
      .filter({ hasText: /wing gundam zero/i })
      .first();
    await card.click();
    await artifact(page, testInfo, "03", "kit-page");

    await page.getByRole("link", { name: "Start building" }).click();
    await expect(page).toHaveURL(/\/build/);
    await expect(page.getByText(/\b1\s*\/\s*\d+/)).toBeVisible();
    await artifact(page, testInfo, "04", "build-step-1");
  });

  test("02 mg zaku — grade filter from query", async ({ page }, testInfo) => {
    skipIfWrongProject(testInfo, 2);

    await fillSearch(page, "mg zaku");
    await artifact(page, testInfo, "02", "search-mg-zaku");

    const cards = page.getByTestId("kit-card");
    await expect
      .poll(async () => cards.count(), { timeout: 10_000 })
      .toBeGreaterThan(0);
    const count = await cards.count();
    for (let i = 0; i < count; i++) {
      const card = cards.nth(i);
      await expect(
        card.locator("div.relative.aspect-\\[4\\/3\\] > span"),
      ).toHaveText("MG");
    }

    const firstText = await cards.first().innerText();
    expect(firstText).toMatch(/zaku/i);
    await artifact(page, testInfo, "03", "mg-zaku-results");
  });

  test("03 typing variants — search quality", async ({ page }, testInfo) => {
    skipIfWrongProject(testInfo, 3);

    const cases: { q: string; pattern: RegExp; slug: string }[] = [
      { q: "rx78", pattern: /rx-78/i, slug: "rx78" },
      { q: "strikefreedom", pattern: /strike freedom/i, slug: "strikefreedom" },
      { q: "nu gundam", pattern: /ν gundam|nu gundam/i, slug: "nu-gundam" },
      {
        q: "barbatos lupis",
        pattern: /barbatos lupus/i,
        slug: "barbatos-lupis",
      },
    ];

    for (let i = 0; i < cases.length; i++) {
      const { q, pattern, slug } = cases[i]!;
      await fillSearch(page, q);
      await expectSearchQuality(page, q, pattern);
      await artifact(
        page,
        testInfo,
        String(i + 1).padStart(2, "0"),
        slug,
      );
    }
  });

  test("04 header — hide on scroll down, show on scroll up", async ({
    page,
  }, testInfo) => {
    skipIfWrongProject(testInfo, 4);

    await openHomeForSearch(page);
    await artifact(page, testInfo, "01", "home-top");

    const header = page.locator("header[data-site-header]");
    await expect(header).toBeVisible();

    const vh = page.viewportSize()?.height ?? 844;
    await page.evaluate((dy) => window.scrollBy(0, dy), vh * 2);
    await page.waitForTimeout(300);

    const hiddenBox = await header.boundingBox();
    expect(hiddenBox).not.toBeNull();
    expect(hiddenBox!.y).toBeLessThan(0);
    await artifact(page, testInfo, "02", "header-hidden");

    await page.evaluate(() => window.scrollBy(0, -200));
    await expect
      .poll(
        async () => {
          const box = await header.boundingBox();
          return box?.y ?? -999;
        },
        { timeout: 2_000 },
      )
      .toBeGreaterThanOrEqual(0);
    await artifact(page, testInfo, "03", "header-visible");

    const bg = await header.evaluate((el) =>
      getComputedStyle(el).backgroundColor,
    );
    const alpha = parseBackgroundAlpha(bg);
    expect(alpha).toBe(1);
    await artifact(page, testInfo, "04", "header-opaque");
  });

  test("05 resume — continue building shelf", async ({ page }, testInfo) => {
    skipIfWrongProject(testInfo, 5);
    skipIfNoPublishedBuild(
      "Requires a published step-by-step build; run without E2E_MANUAL=0 against the live site",
    );

    await fillSearch(page, "wing zero");
    await expectTopFourWithin(page, /wing/i, 5_000);
    await artifact(page, testInfo, "01", "wing-zero-results");

    await page.getByTestId("kit-card").first().click();
    const kitUrl = page.url();
    const idMatch = /\/kits\/(\d+)/.exec(kitUrl);
    expect(idMatch).not.toBeNull();
    const kitId = idMatch![1];

    await page.goto(`/kits/${kitId}/build?step=5`);
    await expect(page.getByText(/\b5\s*\/\s*\d+/)).toBeVisible({
      timeout: 15_000,
    });
    await artifact(page, testInfo, "02", "build-step-5");

    await page.goto("/");
    await expect(
      page.getByRole("heading", { name: "Continue building" }),
    ).toBeVisible({ timeout: 10_000 });
    await expect(page.getByText(/Step 5\b/)).toBeVisible();
    await artifact(page, testInfo, "03", "continue-shelf");

    await page.getByText(/Step 5\b/).click();
    await expect(page).toHaveURL(/step=5/);
    await artifact(page, testInfo, "04", "resumed-build");
  });

  test("06 empty — no results", async ({ page }, testInfo) => {
    skipIfWrongProject(testInfo, 6);

    await fillSearch(page, "zzzzqq");
    await expect(page.getByText('No kits match "zzzzqq"')).toBeVisible({
      timeout: 10_000,
    });
    await expect(page.getByTestId("kit-card")).toHaveCount(0);
    await artifact(page, testInfo, "01", "empty-state");
  });

  test("07 fast typing — debounced URL and results", async ({
    page,
  }, testInfo) => {
    skipIfWrongProject(testInfo, 7);

    await openHomeForSearch(page);
    const search = searchInput(page);
    const query = "wing zero";
    for (const ch of query) {
      await search.pressSequentially(ch, { delay: 30 });
    }
    await artifact(page, testInfo, "01", "typed-wing-zero");

    await page.waitForTimeout(1_500);
    await expect(page).toHaveURL(/q=wing(\+|%20)zero/);
    const firstText = await page.getByTestId("kit-card").first().innerText();
    expect(firstText).toMatch(/wing/i);
    await artifact(page, testInfo, "02", "debounced-results");
  });
});

function parseBackgroundAlpha(cssColor: string): number {
  const rgba = /rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)\s*(?:,\s*([\d.]+)\s*)?\)/.exec(
    cssColor,
  );
  if (rgba) {
    return rgba[4] === undefined ? 1 : Number(rgba[4]);
  }
  if (cssColor.toLowerCase() === "transparent") {
    return 0;
  }
  return 1;
}