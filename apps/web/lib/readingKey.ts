// Plain-English guide to reading Bandai manuals; symbol captions come from the key printed in the manuals.

export type KeySymbol = { id: string; japanese: string; english: string };

export const KEY_SYMBOLS: readonly KeySymbol[] = [
  { id: "glue", japanese: "接着をするところの線", english: "Glue along this line" },
  { id: "sticker", japanese: "シールの番号", english: "Sticker number" },
  { id: "decal", japanese: "デカールの番号", english: "Decal number" },
  { id: "other-side", japanese: "反対側に取り付けるパーツ", english: "Fits on the other side (hidden from view)" },
  { id: "both-sides", japanese: "両側に同じパーツを取り付ける", english: "Same part on both sides" },
  { id: "direction", japanese: "向きに注意して取り付ける", english: "Watch which way it faces" },
  { id: "screw", japanese: "ビスの締めすぎに注意", english: "Don't over-tighten the screw" },
  { id: "cut", japanese: "切り取るところ", english: "Cut this off" },
  { id: "count", japanese: "部品を数値の個数作ります", english: "Build this many" },
  { id: "first", japanese: "先に組み立てます", english: "Build this one first" },
  { id: "after", japanese: "後に組み立てます", english: "Build this one after" },
  { id: "rotate", japanese: "数値に合わせて回転させます", english: "Rotate by this angle" },
  { id: "choose", japanese: "どちらかを選んで取り付ける", english: "Choose one of these" },
  { id: "mirror-move", japanese: "反対側も同じように動かします", english: "Move the other side the same way" },
];

export const PART_CODES: readonly { code: string; english: string }[] = [
  { code: "B⑬", english: "Runner B, part 13" },
  { code: "P.C", english: "Polycaps: the soft joint parts" },
  { code: "P.C⑤", english: "Polycap 5" },
  { code: "5", english: "The piece you built in step 5" },
];

export const WARNINGS: readonly string[] = [
  "Small parts are a choking hazard. Keep away from children under 3.",
  "Parts can have sharp points.",
  "Keep plastic bags away from small children's heads.",
  "Read the manual before you start.",
  "Check part numbers and cut parts off with nippers.",
  "ABS parts can crack if painted; painting them isn't recommended.",
];

export const PLASTICS: readonly { code: string; english: string }[] = [
  { code: "PS", english: "Polystyrene, the main kit plastic" },
  { code: "ABS", english: "Tougher plastic, used for joints" },
  { code: "PE", english: "Polyethylene, the soft polycaps" },
];
