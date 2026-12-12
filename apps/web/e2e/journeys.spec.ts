import { expect, test, type Locator, type Page, type TestInfo } from "@playwright/test";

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

function searchQualityFailure(q: string, top4: string[]): string {
  return `query: "${q}", top4: ${JSON.stringify(top4)}`;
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

function committedQuery(page: Page): string {
  return new URL(page.url()).searchParams.get("q") ?? "";
}

async function top4CardTitles(page: Page): Promise<string[]> {
  const cards = page.getByTestId("kit-card");
  const count = await cards.count();
  const n = Math.min(count, 4);
  const titles: string[] = [];
  for (let i = 0; i < n; i++) {
    titles.push((await cards.nth(i).locator("h3").innerText()).trim());
  }
  return titles;
}

async function searchGridSettled(page: Page): Promise<boolean> {
  return (await page.getByTestId("kit-card-skeleton").count()) === 0;
}

async function waitForCommittedSearch(
  page: Page,
  q: string,
  timeoutMs = 10_000,
): Promise<void> {
  await expect
    .poll(() => committedQuery(page), { timeout: timeoutMs })
    .toBe(q);
  await expect
    .poll(async () => searchGridSettled(page), { timeout: timeoutMs })
    .toBe(true);
}

async function fillSearch(page: Page, query: string) {
  await openHomeForSearch(page);
  await searchInput(page).fill(query);
}

async function observeCommittedSearchWithin(
  page: Page,
  q: string,
  windowMs: number,
  predicate: (top4: string[]) => boolean,
): Promise<string[]> {
  const deadline = Date.now() + windowMs;
  while (Date.now() < deadline) {
    if (committedQuery(page) === q && (await searchGridSettled(page))) {
      const top4 = await top4CardTitles(page);
      if (predicate(top4)) {
        return top4;
      }
    }
    await page.waitForTimeout(16);
  }
  const top4 = await top4CardTitles(page);
  throw new Error(searchQualityFailure(q, top4));
}

async function expectCommittedSearchQuality(
  page: Page,
  q: string,
  pattern: RegExp,
  timeoutMs = 10_000,
): Promise<string[]> {
  await waitForCommittedSearch(page, q, timeoutMs);
  const top4 = await top4CardTitles(page);
  if (!top4.some((t) => pattern.test(t))) {
    throw new Error(searchQualityFailure(q, top4));
  }
  return top4;
}

async function ensureScrollRoom(page: Page, minScrollRange: number) {
  const deadline = Date.now() + 15_000;
  while (Date.now() < deadline) {
    const room = await page.evaluate(
      () => document.documentElement.scrollHeight - window.innerHeight,
    );
    if (room >= minScrollRange) {
      await page.evaluate(() => window.scrollTo(0, 0));
      return;
    }
    await page.evaluate(() =>
      window.scrollTo(0, document.documentElement.scrollHeight),
    );
    await page.evaluate(
      () =>
        new Promise<void>((resolve) => {
          requestAnimationFrame(() => resolve());
        }),
    );
  }
  throw new Error(
    `Insufficient page scroll height for header journey (need ${minScrollRange}px)`,
  );
}

async function readHeaderBackgroundAlpha(header: Locator): Promise<number> {
  return header.evaluate((el) => {
    const source = getComputedStyle(el).backgroundColor;
    const probe = document.createElement("div");
    probe.style.backgroundColor = source;
    document.body.appendChild(probe);
    const computed = getComputedStyle(probe).backgroundColor;
    document.body.removeChild(probe);

    const canvas = document.createElement("canvas");
    canvas.width = 1;
    canvas.height = 1;
    const ctx = canvas.getContext("2d");
    if (!ctx) {
      throw new Error(
        `cannot determine header background alpha: canvas unavailable (source: ${source})`,
      );
    }
    ctx.fillStyle = computed;
    ctx.fillRect(0, 0, 1, 1);
    const [, , , a] = ctx.getImageData(0, 0, 1, 1).data;
    if (a === undefined) {
      throw new Error(
        `cannot determine header background alpha from computed color: ${computed}`,
      );
    }
    return a / 255;
  });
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

    const q = "wing zero";
    const pattern = /wing gundam zero/i;
    await searchInput(page).fill(q);
    const top4 = await observeCommittedSearchWithin(
      page,
      q,
      1_000,
      (titles) => titles.some((t) => pattern.test(t)),
    );
    await artifact(page, testInfo, "02", "search-wing-zero");

    const matchIndex = top4.findIndex((t) => pattern.test(t));
    expect(matchIndex).toBeGreaterThanOrEqual(0);
    await page.getByTestId("kit-card").nth(matchIndex).click();
    await artifact(page, testInfo, "03", "kit-page");

    await page.getByRole("link", { name: "Start building" }).click();
    await expect(page).toHaveURL(/\/build/);
    await expect(page.getByText(/\b1\s*\/\s*\d+/)).toBeVisible();
    await artifact(page, testInfo, "04", "build-step-1");
  });

  test("02 mg zaku — grade filter from query", async ({ page }, testInfo) => {
    skipIfWrongProject(testInfo, 2);

    const q = "mg zaku";
    await fillSearch(page, q);
    await waitForCommittedSearch(page, q);
    await artifact(page, testInfo, "02", "search-mg-zaku");

    const cards = page.getByTestId("kit-card");
    const count = await cards.count();
    const top4 = await top4CardTitles(page);

    for (let i = 0; i < count; i++) {
      const badge = cards.nth(i).locator("[data-grade-badge]");
      const text = await badge.textContent();
      if (text?.trim() !== "MG") {
        throw new Error(searchQualityFailure(q, top4));
      }
    }

    if (!/zaku/i.test(top4[0] ?? "")) {
      throw new Error(searchQualityFailure(q, top4));
    }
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
      await expectCommittedSearchQuality(page, q, pattern);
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
    const scrollDownBy = vh * 2;
    await ensureScrollRoom(page, scrollDownBy);

    const scrollBefore = await page.evaluate(() => window.scrollY);
    await page.evaluate((dy) => window.scrollBy(0, dy), scrollDownBy);

    await expect
      .poll(async () => {
        const y = await page.evaluate(() => window.scrollY);
        return y - scrollBefore;
      }, { timeout: 5_000 })
      .toBeGreaterThanOrEqual(scrollDownBy);

    await expect
      .poll(
        async () => {
          const box = await header.boundingBox();
          if (!box) return false;
          return box.y + box.height <= 0;
        },
        { timeout: 3_000 },
      )
      .toBe(true);
    await artifact(page, testInfo, "02", "header-hidden");

    const scrollAtHidden = await page.evaluate(() => window.scrollY);
    expect(scrollAtHidden).toBeGreaterThan(64);

    const scrollTarget = scrollAtHidden - 200;
    await page.evaluate((y) => window.scrollTo(0, y), scrollTarget);
    await expect
      .poll(async () => scrollAtHidden - (await page.evaluate(() => window.scrollY)))
      .toBeGreaterThanOrEqual(200);
    expect(await page.evaluate(() => window.scrollY)).toBeGreaterThan(0);

    await expect
      .poll(
        async () => {
          const box = await header.boundingBox();
          if (!box) return false;
          return box.y >= 0 && box.y + box.height > 0;
        },
        { timeout: 5_000 },
      )
      .toBe(true);
    await artifact(page, testInfo, "03", "header-visible");

    const alpha = await readHeaderBackgroundAlpha(header);
    expect(alpha).toBe(1);
    await artifact(page, testInfo, "04", "header-opaque");
  });

  test("05 resume — continue building shelf", async ({ page }, testInfo) => {
    skipIfWrongProject(testInfo, 5);
    skipIfNoPublishedBuild(
      "Requires a published step-by-step build; run without E2E_MANUAL=0 against the live site",
    );

    const q = "wing zero";
    await fillSearch(page, q);
    await waitForCommittedSearch(page, q);
    const top4 = await top4CardTitles(page);
    if (top4.length === 0) {
      throw new Error(searchQualityFailure(q, top4));
    }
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
    const continueSection = page.getByRole("region", {
      name: "Continue building",
    });
    await expect(continueSection).toBeVisible({ timeout: 10_000 });
    const resumeLink = continueSection.getByRole("link", { name: /Step 5\b/ });
    await expect(resumeLink).toHaveAttribute(
      "href",
      `/kits/${kitId}/build?step=5`,
    );
    await artifact(page, testInfo, "03", "continue-shelf");

    await resumeLink.click();
    await expect
      .poll(() => {
        const u = new URL(page.url());
        return (
          u.pathname === `/kits/${kitId}/build` &&
          u.searchParams.get("step") === "5"
        );
      })
      .toBe(true);
    await artifact(page, testInfo, "04", "resumed-build");
  });

  test("06 empty — no results", async ({ page }, testInfo) => {
    skipIfWrongProject(testInfo, 6);

    const q = "zzzzqq";
    await fillSearch(page, q);
    await waitForCommittedSearch(page, q);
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
    const q = "wing zero";
    for (const ch of q) {
      await search.pressSequentially(ch, { delay: 30 });
    }

    await observeCommittedSearchWithin(
      page,
      q,
      1_500,
      (top4) => top4.length > 0 && /wing/i.test(top4[0] ?? ""),
    );
    await artifact(page, testInfo, "01", "typed-wing-zero");
    await artifact(page, testInfo, "02", "debounced-results");
  });
});