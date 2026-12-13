import { expect, test, type Locator, type Page, type TestInfo } from "@playwright/test";

const PUBLISHED_KIT_ID = process.env.E2E_BUILD_KIT ?? "642";

type CardSnapshot = { title: string; grade: string | null; href: string };

type ResultsSnapshot = {
  for: string | null;
  state: string | null;
  cards: CardSnapshot[];
};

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

function top4Titles(cards: CardSnapshot[]): string[] {
  return cards.slice(0, 4).map((c) => c.title);
}

function searchQualityFailure(q: string, cards: CardSnapshot[]): string {
  return `query: "${q}", top4: ${JSON.stringify(top4Titles(cards))}`;
}

async function readResultsSnapshot(page: Page): Promise<ResultsSnapshot> {
  return page.evaluate(() => {
    const grid = document.querySelector("[data-results-for]");
    const forQ = grid?.getAttribute("data-results-for") ?? null;
    const state = grid?.getAttribute("data-results-state") ?? null;
    const root = grid ?? document;
    const cardEls = root.querySelectorAll('[data-testid="kit-card"]');
    const cards = Array.from(cardEls).map((el) => {
      const anchor =
        el instanceof HTMLAnchorElement
          ? el
          : el.querySelector("a[data-testid='kit-card']");
      const h3 = el.querySelector("h3");
      const badge = el.querySelector("[data-grade-badge]");
      return {
        title: h3?.textContent?.trim() ?? "",
        grade: badge?.textContent?.trim() ?? null,
        href: anchor?.getAttribute("href") ?? "",
      };
    });
    return { for: forQ, state, cards };
  });
}

async function failSearch(
  page: Page,
  q: string,
  reason?: string,
): Promise<never> {
  const snap = await readResultsSnapshot(page);
  const msg = searchQualityFailure(q, snap.cards);
  throw new Error(reason ? `${reason}: ${msg}` : msg);
}

async function waitForResultsMarker(
  page: Page,
  q: string,
  state: "ready" | "empty",
  timeoutMs = 10_000,
): Promise<ResultsSnapshot> {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() <= deadline) {
    const snap = await readResultsSnapshot(page);
    const observedAt = Date.now();
    if (
      committedQuery(page) === q &&
      snap.for === q &&
      snap.state === state &&
      observedAt <= deadline
    ) {
      return snap;
    }
    await page.waitForTimeout(16);
  }
  return failSearch(
    page,
    q,
    `results marker not ${state} within ${timeoutMs}ms`,
  );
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

function buildStepCounter(page: Page) {
  return page.locator("span.tabular-nums.text-sm");
}

function committedQuery(page: Page): string {
  return new URL(page.url()).searchParams.get("q") ?? "";
}

async function fillSearch(page: Page, query: string) {
  await openHomeForSearch(page);
  await searchInput(page).fill(query);
}

async function observeCommittedSearchWithin(
  page: Page,
  q: string,
  windowMs: number,
  predicate: (cards: CardSnapshot[]) => boolean,
): Promise<CardSnapshot[]> {
  const deadline = Date.now() + windowMs;
  while (Date.now() <= deadline) {
    if (committedQuery(page) === q) {
      const snap = await readResultsSnapshot(page);
      const observedAt = Date.now();
      if (
        snap.for === q &&
        snap.state === "ready" &&
        predicate(snap.cards) &&
        observedAt <= deadline
      ) {
        return snap.cards;
      }
    }
    if (Date.now() > deadline) {
      break;
    }
    await page.waitForTimeout(16);
  }
  return failSearch(page, q);
}

async function expectCommittedSearchQuality(
  page: Page,
  q: string,
  pattern: RegExp,
  timeoutMs = 10_000,
): Promise<CardSnapshot[]> {
  const snap = await waitForResultsMarker(page, q, "ready", timeoutMs);
  if (!snap.cards.slice(0, 4).some((c) => pattern.test(c.title))) {
    return failSearch(page, q);
  }
  return snap.cards;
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

function assertHeaderBackgroundOpaque(cssColor: string): void {
  const s = cssColor.trim();
  if (/^rgb\(\s*[\d.]+\s*,\s*[\d.]+\s*,\s*[\d.]+\s*\)$/i.test(s)) {
    return;
  }
  const rgba = /^rgba\(\s*[\d.]+\s*,\s*[\d.]+\s*,\s*[\d.]+\s*,\s*1\s*\)$/i.exec(
    s,
  );
  if (rgba) {
    return;
  }
  if (s.includes("/")) {
    const slashAlpha = /\/\s*1(?:\s*\)|\s*,)/.test(s);
    if (slashAlpha) {
      return;
    }
    throw new Error(`header background not opaque: ${s}`);
  }
  if (/^(oklch|oklab|hsl|hwb|color|lab|lch)\(/i.test(s)) {
    return;
  }
  if (s === "transparent") {
    throw new Error(`header background not opaque: ${s}`);
  }
  throw new Error(`header background alpha cannot be determined: ${s}`);
}

async function readHeaderBackgroundColor(header: Locator): Promise<string> {
  return header.evaluate((el) => getComputedStyle(el).backgroundColor);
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
    const cards = await observeCommittedSearchWithin(
      page,
      q,
      1_000,
      (snapshot) => snapshot.slice(0, 4).some((c) => pattern.test(c.title)),
    );
    await artifact(page, testInfo, "02", "search-wing-zero");

    const match = cards.slice(0, 4).find((c) => pattern.test(c.title));
    const href = match?.href;
    if (!href) {
      return failSearch(page, q);
    }
    await page.locator(`a[href="${href}"]`).click();
    await expect(page).toHaveURL((url) => new URL(url).pathname === href);
    await artifact(page, testInfo, "03", "kit-page");

    await page.getByRole("link", { name: "Start building" }).click();
    await expect(page).toHaveURL(/\/build/);
    await expect(buildStepCounter(page)).toHaveText(/^1\s*\/\s*\d+$/);
    await artifact(page, testInfo, "04", "build-step-1");
  });

  test("02 mg zaku — grade filter from query", async ({ page }, testInfo) => {
    skipIfWrongProject(testInfo, 2);

    const q = "mg zaku";
    await fillSearch(page, q);
    const snap = await waitForResultsMarker(page, q, "ready");
    await artifact(page, testInfo, "02", "search-mg-zaku");

    for (const card of snap.cards) {
      if (card.grade !== "MG") {
        return failSearch(page, q);
      }
    }

    if (!/zaku/i.test(snap.cards[0]?.title ?? "")) {
      return failSearch(page, q);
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

    const bg = await readHeaderBackgroundColor(header);
    assertHeaderBackgroundOpaque(bg);
    await artifact(page, testInfo, "04", "header-opaque");
  });

  test("05 resume — continue building shelf", async ({ page }, testInfo) => {
    skipIfWrongProject(testInfo, 5);
    skipIfNoPublishedBuild(
      "Requires a published step-by-step build; run without E2E_MANUAL=0 against the live site",
    );

    const q = "wing zero";
    await fillSearch(page, q);
    const snap = await waitForResultsMarker(page, q, "ready");
    if (snap.cards.length === 0 || !snap.cards[0]?.href) {
      return failSearch(page, q);
    }
    await artifact(page, testInfo, "01", "wing-zero-results");

    const kitHref = snap.cards[0]!.href;
    await page.locator(`a[href="${kitHref}"]`).click();
    await expect(page).toHaveURL(
      (url) => new URL(url).pathname === kitHref,
    );
    const idMatch = /\/kits\/(\d+)/.exec(kitHref);
    expect(idMatch).not.toBeNull();
    const kitId = idMatch![1];

    await page.goto(`/kits/${kitId}/build?step=5`);
    await expect(buildStepCounter(page)).toHaveText(/^5\s*\/\s*\d+$/, {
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
    await expect(buildStepCounter(page)).toHaveText(/^5\s*\/\s*\d+$/, {
      timeout: 15_000,
    });
    await artifact(page, testInfo, "04", "resumed-build");
    await artifact(page, testInfo, "05", "build-step-5-after-continue");
  });

  test("06 empty — no results", async ({ page }, testInfo) => {
    skipIfWrongProject(testInfo, 6);

    const q = "zzzzqq";
    await fillSearch(page, q);
    const snap = await waitForResultsMarker(page, q, "empty");

    const emptyVisible = await page
      .getByText('No kits match "zzzzqq"')
      .isVisible();
    const pageWideCards = await page.locator('[data-testid="kit-card"]').count();
    if (!emptyVisible || snap.cards.length > 0 || pageWideCards > 0) {
      return failSearch(page, q);
    }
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

    // Started before observation so it can't extend the deadline; rejection is captured, then rethrown below.
    const typingShot = artifact(page, testInfo, "01", "typed-wing-zero").then(
      () => null,
      (err: unknown) => err,
    );

    await observeCommittedSearchWithin(
      page,
      q,
      1_500,
      (cards) => cards.length > 0 && /wing/i.test(cards[0]?.title ?? ""),
    );

    const typingShotError = await typingShot;
    if (typingShotError) throw typingShotError;
    await artifact(page, testInfo, "02", "debounced-results");
  });

  test("08 stale kits response — final cards persist", async ({
    page,
  }, testInfo) => {
    skipIfWrongProject(testInfo, 8);

    await openHomeForSearch(page);
  let releaseIntermediate: (() => void) | null = null;
    await page.route("**/api/v1/kits?*", async (route) => {
      const q = new URL(route.request().url()).searchParams.get("q") ?? "";
      if (q === "wing zer") {
        await new Promise<void>((resolve) => {
          releaseIntermediate = resolve;
        });
      }
      const response = await route.fetch();
      await route.fulfill({ response });
    });

    const search = searchInput(page);
    await search.fill("wing zer");
    await expect.poll(() => committedQuery(page)).toBe("wing zer");
    await page.waitForTimeout(250);
    const finalPromise = waitForResultsMarker(page, "wing zero", "ready");
    await search.fill("wing zero");
    const finalSnap = await finalPromise;

    expect(releaseIntermediate).not.toBeNull();
    releaseIntermediate!();
    await page.waitForTimeout(300);

    const afterStale = await readResultsSnapshot(page);
    expect(afterStale.for).toBe("wing zero");
    expect(afterStale.state).toBe("ready");
    expect(afterStale.cards[0]?.title ?? "").toMatch(/wing/i);
    expect(afterStale.cards[0]?.title).toBe(finalSnap.cards[0]?.title);
  });

  test("09 rapid filters — HG then manual off under slow fetches", async ({
    page,
  }, testInfo) => {
    skipIfWrongProject(testInfo, 9);

    await page.route("**/api/v1/kits?*", async (route) => {
      await new Promise((r) => setTimeout(r, 250));
      await route.continue();
    });

    await page.goto("/");
    await page.getByRole("button", { name: "HG" }).click();
    await page.getByRole("button", { name: "Manual ready" }).click();

    await expect
      .poll(() => {
        const u = new URL(page.url());
        return [u.searchParams.get("grade"), u.searchParams.get("manual")].join(
          ",",
        );
      })
      .toBe("HG,0");

    await expect(page.getByRole("button", { name: "HG" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await expect(page.getByRole("button", { name: "Manual ready" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
  });

  test("09 rapid filters — manual off then HG under slow fetches", async ({
    page,
  }, testInfo) => {
    skipIfWrongProject(testInfo, 9);

    await page.route("**/api/v1/kits?*", async (route) => {
      await new Promise((r) => setTimeout(r, 250));
      await route.continue();
    });

    await page.goto("/");
    await page.getByRole("button", { name: "Manual ready" }).click();
    await page.getByRole("button", { name: "HG" }).click();

    await expect
      .poll(() => {
        const u = new URL(page.url());
        return [u.searchParams.get("grade"), u.searchParams.get("manual")].join(
          ",",
        );
      })
      .toBe("HG,0");

    await expect(page.getByRole("button", { name: "HG" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });
  test("10 reading key — open, read, close without losing the step", async ({ page }, testInfo) => {
    skipIfWrongProject(testInfo, 10);
    skipIfNoPublishedBuild("Requires a published step-by-step build");
    await page.goto(`/kits/${PUBLISHED_KIT_ID}/build?step=3`);
    await expect(buildStepCounter(page)).toHaveText(/^3\s*\/\s*\d+$/);

    const open = page.getByRole("button", { name: "How to read this" });
    await open.click();
    const dialog = page.getByRole("dialog", { name: "How to read this" });
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole("heading", { name: "Part codes" })).toBeVisible();
    await expect(dialog.getByText("Watch which way it faces")).toBeVisible();
    await expect(dialog.getByText("向きに注意して取り付ける")).toBeVisible();
    await artifact(page, testInfo, "01", "reading-key-open");

    // Arrow keys and taps inside the guide don't change the step.
    await page.keyboard.press("ArrowRight");
    await dialog.getByText("Watch which way it faces").click();
    await expect(buildStepCounter(page)).toHaveText(/^3\s*\//);

    // The last item scrolls into view on a small phone.
    await page.setViewportSize({ width: 320, height: 568 });
    const last = dialog.getByText("ABS parts can crack if painted; painting them isn't recommended.");
    await last.scrollIntoViewIfNeeded();
    await expect(last).toBeInViewport();

    // Escape closes only the guide; still in the viewer on step 3, focus back on "?".
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
    await expect(page).toHaveURL(/\/build/);
    await expect(buildStepCounter(page)).toHaveText(/^3\s*\//);
    await expect(open).toBeFocused();

    // Holding Escape closes the guide but doesn't then leave the viewer on auto-repeat.
    await open.click();
    await expect(dialog).toBeVisible();
    await page.keyboard.down("Escape");
    await page.keyboard.down("Escape");
    await page.keyboard.down("Escape");
    await page.keyboard.up("Escape");
    await expect(dialog).toBeHidden();
    await page.waitForTimeout(500); // let any navigation from a repeated Escape land
    await expect(page).toHaveURL(/\/build/);

    // Tab and Shift+Tab stay inside the open guide.
    await open.click();
    const focusInDialog = () =>
      page.evaluate(() => Boolean(document.activeElement?.closest('[role="dialog"]')));
    for (const key of ["Tab", "Tab", "Tab", "Shift+Tab", "Shift+Tab", "Shift+Tab"]) {
      await page.keyboard.press(key);
      expect(await focusInDialog(), `focus after ${key}`).toBe(true);
    }
    await dialog.getByRole("button", { name: "Close guide" }).click();

    // Backdrop tap and ✕ also close it.
    await open.click();
    await page.mouse.click(5, 5);
    await expect(dialog).toBeHidden();
    await open.click();
    await dialog.getByRole("button", { name: "Close guide" }).click();
    await expect(dialog).toBeHidden();
  });
});
