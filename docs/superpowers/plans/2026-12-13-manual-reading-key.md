# How-to-read Key Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a "How to read this" guide to the step viewer. It explains Bandai part codes, the 14 standard symbols, and the front-page warnings and plastic types in plain English.

**Architecture:** The guide's content lives in a typed data module (`lib/readingKey.ts`), checked with vitest. A client component (`ReadingKey.tsx`) renders it as a modal dialog. `Viewer.tsx` adds a `?` header button and treats the open guide as an overlay. While the guide is open:
- swipes and arrow keys do nothing;
- Escape closes the guide instead of leaving the viewer.

Behaviour is verified with a Playwright journey against the seeded local kit 642.

**Tech Stack:** Next.js 15 (App Router, client components), Tailwind v4, vitest, Playwright.

**Spec:** `docs/superpowers/specs/2026-12-13-manual-reading-key-design.md`

## Global Constraints

- Lives only in the build viewer (`apps/web/app/kits/[id]/build/`). No API, DB or kit-page changes.
- Placement: a `?` button in the viewer header, between the title and the step counter, with `aria-label="How to read this"`.
- Dialog: `role="dialog"`, `aria-modal="true"`, `aria-labelledby` pointing at a visible heading "How to read this".
  - Focus moves into the dialog on open and returns to the `?` button on close.
  - It closes with ✕ (`aria-label="Close guide"`), Escape, or a tap on the backdrop.
- Layout: a bottom sheet on phones (`items-end`, full width, `max-h-[85dvh]`, scrollable). On `sm:` and up, a centred panel (`max-w-lg`).
  - Three sections with these exact headings: "Part codes", "Symbols", "Warnings and plastics".
- Symbols are our own simple inline SVG or text lookalikes. No cropped Bandai artwork.
- Copy is exactly the spec's tables and bullets (reproduced in Task 1).
- Tailwind v4: use only colours already defined in `apps/web/app/globals.css` or Tailwind defaults.
- No new npm dependencies.

## Review Focus

- **Escape while the guide is open** must close only the guide. The viewer must not navigate to the kit page. Pinned in Task 2's journey.
- **Arrow keys while the guide is open** must not change the step. Pinned in Task 2's journey.
- **Taps and swipes inside the guide** (scrolling the sheet on a phone) must not register as step swipes. The viewer's main column goes `inert` while the guide is open, as it does for "Whole page". Pinned in Task 2's journey with a click inside the panel, then a check that the step is unchanged.
- **Small phones (320 × 568):** the sheet must scroll to its last item without the page itself scrolling. Pinned in Task 2's journey: the last warning is scrolled into view and visible.
- **Opening the guide while "Whole page" is open** is impossible, because the header is inert under that overlay. No test needed; noted for the reviewer.

---

### Task 1: Guide content module

**Files:**
- Create: `apps/web/lib/readingKey.ts`
- Test: `apps/web/lib/readingKey.test.ts`

**Interfaces:**
- Produces:
  - `export type KeySymbol = { id: string; japanese: string; english: string }`
  - `export const KEY_SYMBOLS: readonly KeySymbol[]` (14 entries, in the spec's table order)
  - `export const PART_CODES: readonly { code: string; english: string }[]`
  - `export const WARNINGS: readonly string[]`
  - `export const PLASTICS: readonly { code: string; english: string }[]`

Exact `id`s for KEY_SYMBOLS, in order: `glue`, `sticker`, `decal`, `other-side`, `both-sides`, `direction`, `screw`, `cut`, `count`, `first`, `after`, `rotate`, `choose`, `mirror-move`.

Exact copy. The `japanese` and `english` columns come verbatim from the spec table:

| id | japanese | english |
|---|---|---|
| glue | 接着をするところの線 | Glue along this line |
| sticker | シールの番号 | Sticker number |
| decal | デカールの番号 | Decal number |
| other-side | 反対側に取り付けるパーツ | Fits on the other side (hidden from view) |
| both-sides | 両側に同じパーツを取り付ける | Same part on both sides |
| direction | 向きに注意して取り付ける | Watch which way it faces |
| screw | ビスの締めすぎに注意 | Don't over-tighten the screw |
| cut | 切り取るところ | Cut this off |
| count | 部品を数値の個数作ります | Build this many |
| first | 先に組み立てます | Build this one first |
| after | 後に組み立てます | Build this one after |
| rotate | 数値に合わせて回転させます | Rotate by this angle |
| choose | どちらかを選んで取り付ける | Choose one of these |
| mirror-move | 反対側も同じように動かします | Move the other side the same way |

PART_CODES:
- `B⑬`: "Runner B, part 13"
- `P.C`: "Polycaps: the soft joint parts"
- `P.C⑤`: "Polycap 5"
- `5` (boxed): "The piece you built in step 5"

WARNINGS, in order:
1. "Small parts are a choking hazard. Keep away from children under 3."
2. "Parts can have sharp points."
3. "Keep plastic bags away from small children's heads."
4. "Read the manual before you start."
5. "Check part numbers and cut parts off with nippers."
6. "ABS parts can crack if painted; painting them isn't recommended."

PLASTICS:
- `PS`: "Polystyrene, the main kit plastic"
- `ABS`: "Tougher plastic, used for joints"
- `PE`: "Polyethylene, the soft polycaps"

- [ ] **Step 1: Write the failing test** `apps/web/lib/readingKey.test.ts`

```ts
import { describe, expect, it } from "vitest";
import { KEY_SYMBOLS, PART_CODES, PLASTICS, WARNINGS } from "./readingKey";

describe("reading key content", () => {
  it("has the 14 standard symbols in manual order with unique ids", () => {
    expect(KEY_SYMBOLS.map((s) => s.id)).toEqual([
      "glue", "sticker", "decal", "other-side", "both-sides", "direction", "screw",
      "cut", "count", "first", "after", "rotate", "choose", "mirror-move",
    ]);
    expect(new Set(KEY_SYMBOLS.map((s) => s.id)).size).toBe(14);
  });
  it("pairs each symbol with its Japanese caption and English meaning", () => {
    const direction = KEY_SYMBOLS.find((s) => s.id === "direction")!;
    expect(direction.japanese).toBe("向きに注意して取り付ける");
    expect(direction.english).toBe("Watch which way it faces");
    for (const s of KEY_SYMBOLS) {
      expect(s.japanese.length).toBeGreaterThan(0);
      expect(s.english.length).toBeGreaterThan(0);
    }
  });
  it("explains part codes, warnings and plastics", () => {
    expect(PART_CODES.map((p) => p.code)).toEqual(["B⑬", "P.C", "P.C⑤", "5"]);
    expect(WARNINGS).toHaveLength(6);
    expect(PLASTICS.map((p) => p.code)).toEqual(["PS", "ABS", "PE"]);
  });
});
```

- [ ] **Step 2: Run it and confirm it fails**

Run: `cd apps/web && npx vitest run lib/readingKey.test.ts`
Expected: FAIL, because `./readingKey` can't be resolved.

- [ ] **Step 3: Implement `apps/web/lib/readingKey.ts`** with the types and the exact copy above, as `as const` arrays typed with the exported types.

- [ ] **Step 4: Run it and confirm it passes**

Run: `cd apps/web && npx vitest run lib/readingKey.test.ts && npx tsc --noEmit`
Expected: 3 tests pass, and tsc exits 0.

- [ ] **Step 5: Commit**

```bash
git add apps/web/lib/readingKey.ts apps/web/lib/readingKey.test.ts
git commit -m "feat(web): reading key content for the step viewer"
```

### Task 2: Guide dialog wired into the viewer

**Files:**
- Create: `apps/web/app/kits/[id]/build/ReadingKey.tsx`
- Modify: `apps/web/app/kits/[id]/build/Viewer.tsx` (header around lines 231-247, the overlay state around 37-45 and 113-143, the overlay render around 330)
- Test: `apps/web/e2e/journeys.spec.ts` (new journey 10)

**Interfaces:**
- Consumes: `KEY_SYMBOLS`, `PART_CODES`, `WARNINGS`, `PLASTICS` from `lib/readingKey` (Task 1).
- Produces: `export function ReadingKey({ onClose }: { onClose: () => void }): JSX.Element`. The parent renders it only while open; on mount it focuses its ✕ button.

**Viewer changes:**
- `const [keyOpen, setKeyOpen] = useState(false)` and `keyBtnRef`.
- `overlayActive` becomes `(pageOpen && Boolean(page)) || keyOpen`. That covers `inert` on the main column, `applyStep` blocked via `overlayActiveRef`, arrow keys swallowed, and `cancelPendingGesture()` on open.
  - The existing `overlayRef.current?.focus()` effect must only run for the whole-page overlay.
- Escape handler: if `keyOpen`, close the guide and return focus to `keyBtnRef` (mirroring `closeWholePage`); otherwise keep today's behaviour.
- The header `?` button sits between the title `div` and the counter `span`:
  - `aria-label="How to read this"`, `data-viewer-control`, `h-10 w-10` like ✕;
  - `onClick`: `cancelPendingGesture(); setKeyOpen(true)`.
- Render `{keyOpen && <ReadingKey onClose={closeKey} />}` next to the whole-page overlay.

**ReadingKey layout:**
- A fixed `z-50` backdrop (`bg-black/70`). A click on the backdrop itself (target === currentTarget) calls `onClose`.
- The panel follows the Global Constraints layout, in a light theme: `bg-white text-gray-900`.
- **Symbols section:** one row per symbol with a 32px lookalike icon, the English meaning, and the Japanese caption in small grey text, so it can be matched to the manual.
  - Icon per id: brush stroke (glue), ㋐ in a square (sticker), Ⓐ (decal), a filled diamond with arrows (other-side), arrows pointing inward (both-sides), a black square with "!" (direction), a screw with a mark (screw), nippers (cut), "×2" (count), a ring with a small filled dot (first), a filled circle with a small ring (after), "180°" with a curved arrow (rotate), a square split diagonally (choose), mirrored curved arrows (mirror-move).
  - Plain inline SVG at `viewBox="0 0 32 32"`, `aria-hidden="true"`.

- [ ] **Step 1: Write the failing journey** in `apps/web/e2e/journeys.spec.ts`

Use the file's existing helpers and conventions (`skipIfWrongProject(testInfo, N)`, `skipIfNoPublishedBuild(...)`, `buildStepCounter(page)`, `artifact(...)`). It runs only when a published build exists (kit 642 locally via `npm run e2e:seed-local`).

```ts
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

  // Escape closes only the guide; we're still in the viewer on step 3, focus back on "?".
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(page).toHaveURL(/\/build/);
  await expect(buildStepCounter(page)).toHaveText(/^3\s*\//);
  await expect(open).toBeFocused();

  // Backdrop tap and ✕ also close it.
  await open.click();
  await page.mouse.click(5, 5);
  await expect(dialog).toBeHidden();
  await open.click();
  await dialog.getByRole("button", { name: "Close guide" }).click();
  await expect(dialog).toBeHidden();
});
```

`PUBLISHED_KIT_ID`: use the constant the spec file already uses for the seeded kit, if one exists. Otherwise add `const PUBLISHED_KIT_ID = process.env.E2E_BUILD_KIT ?? "642";` at the top of the file.

- [ ] **Step 2: Run it and confirm it fails**

Run, with the local API and web servers up and the kit seeded: `cd apps/web && npm run e2e:seed-local && npx playwright test -g "10 reading key" --reporter=line`
Expected: FAIL, with no "How to read this" button.

- [ ] **Step 3: Implement `ReadingKey.tsx` and the Viewer changes** as specified above.

- [ ] **Step 4: Run the journey, the unit tests and the build**

Run: `cd apps/web && npx playwright test -g "10 reading key" --reporter=line --repeat-each=5 && npx vitest run && npx tsc --noEmit && npm run build`
Expected: journey 10 passes 5/5 (it runs on the phone project only, per `runsOnProject`), vitest all pass, tsc exits 0, and the build succeeds.

- [ ] **Step 5: Run the full suite to confirm nothing else regressed**

Run: `cd apps/web && npx playwright test --reporter=line -g "01|05|10" && E2E_MANUAL=0 npx playwright test --reporter=line`
Expected: no failures. In manual mode locally only journeys 1, 5 and 10 run, because the local DB has 1 manual-ready kit.

- [ ] **Step 6: Commit**

```bash
git add "apps/web/app/kits/[id]/build/ReadingKey.tsx" "apps/web/app/kits/[id]/build/Viewer.tsx" apps/web/e2e/journeys.spec.ts
git commit -m "feat(web): how-to-read guide in the step viewer"
```
