# How-to-read key for the step viewer — design

Status: short design (small change). Approach picked by the user on 2026-12-13 in the Inbox thread "Gunpla: English manual translation".

## Intent

The user's request: "English translation of the Japanese text in the manuals". Asked why, they said: "i think it was just so many things on the page it be nice to seek some familiarity."

So the goal is to make a busy step readable: what the letters and numbers mean, what the small symbols say, and what the warnings say. Translating individual sentences is not the goal.

## Approaches considered

- **A · How-to-read key (picked).** A button in the step viewer opens one plain-English guide to part codes, the standard Bandai symbols and the front-page warnings. Written once, it covers every kit, because Bandai reuses the same symbol set.
- **B · Key plus English under each step.** Would need OCR and translation of the notes in about 2,000 manuals, with quality checking. Many steps have no notes, and newer kits already print English. Deferred until A is in use and a gap remains.
- **C · Tap symbols on the step picture.** Would need per-step symbol detection, harder than the panel detector we built. Deferred.

## Goals

- From any build step, one tap opens a guide covering:
  - **Part codes:** `B⑬` = runner B, part 13. `P.C` = polycaps (soft joint parts), and `P.C⑤` is polycap 5. A number in a box (`5`, `7`) refers to a sub-assembly built in that earlier step.
  - **The 14 standard symbols**, taken from the key Bandai prints at the front of its manuals (read off kit 215 HGUC Bawoo, page 3):

| Japanese caption | Plain English |
|---|---|
| 接着をするところの線 | Glue along this line |
| シールの番号 (㋐) | Sticker number |
| デカールの番号 (Ⓐ) | Decal number |
| 反対側に取り付けるパーツ | Fits on the other side (hidden from view) |
| 両側に同じパーツを取り付ける | Same part on both sides |
| 向きに注意して取り付ける (!) | Watch which way it faces |
| ビスの締めすぎに注意 | Don't over-tighten the screw |
| 切り取るところ | Cut this off |
| 部品を数値の個数作ります (×2) | Build this many |
| 先に組み立てます | Build this one first |
| 後に組み立てます | Build this one after |
| 数値に合わせて回転させます (180°) | Rotate by this angle |
| どちらかを選んで取り付ける | Choose one of these |
| 反対側も同じように動かします | Move the other side the same way |

  - **Front-page warnings, in brief:**
    - Small parts are a choking hazard; keep away from children under 3.
    - Parts can have sharp points.
    - Keep plastic bags away from small children's heads.
    - Read the manual before you start.
    - Check part numbers and cut parts off with nippers.
    - ABS parts can crack if painted; painting them isn't recommended.
  - **Plastic types** printed in the parts list: PS = polystyrene (the main kit plastic), ABS (tougher, for joints), PE = polyethylene (soft polycaps).
- The guide opens over the step and closes with ✕, Escape, or a tap outside it. The step you were on is unchanged.

## Non-goals

- Per-kit or per-step translation (approaches B and C).
- Anything outside the step viewer. The kit page stays as it is.

## Anti-goals

- The guide must not hide the step in a way that loses your place. It must not trigger swipe or step navigation.
- Nothing per kit to maintain.

## Constraints

- It lives in `apps/web/app/kits/[id]/build/Viewer.tsx`. It reuses that file's existing overlay pattern: the "Whole page" overlay sets `inert` on the viewer and marks controls with `data-viewer-control`, so swipes ignore them.
- Static content only: no API or database change, so only the web service is deployed.
- Accessible: a dialog role with a label, focus moved into the guide on open and back to the button on close, and Escape closes it.
- Tailwind v4. Use colour names already defined in `globals.css`.

## Calls I made (the user can correct these)

- **Placement:** a `?` button in the viewer header, between the title and the step counter, labelled "How to read this". The header is always visible and the footer already has three controls.
- **Symbols:** drawn as our own simple SVG or text lookalikes, not cropped from Bandai's art, to stay clear of the rehosting question. Each looks close enough to match the manual (×2, !, 180°, scissors and so on).
- **Layout:** a bottom sheet on phones and a centred panel on desktop, scrollable, in three sections: Part codes, Symbols, Warnings and plastics.
- **No first-visit hint:** the `?` button is enough.

## Left to the builder

- Exact SVG drawings and spacing.
- Whether the content lives in a small data file or inline in a component.
- Tests: a vitest or Playwright check that the guide opens, closes with Escape, returns focus and leaves the step unchanged. Plus one e2e beat added to the build-step journey.
