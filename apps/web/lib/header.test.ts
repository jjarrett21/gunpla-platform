import { describe, expect, it } from "vitest";
import { nextHeaderVisible } from "./header";

describe("nextHeaderVisible", () => {
  const cases: {
    name: string;
    prevY: number;
    y: number;
    visible: boolean;
    expected: boolean;
  }[] = [
    {
      name: "top of page shows header even when previously hidden",
      prevY: 20,
      y: 0,
      visible: false,
      expected: true,
    },
    {
      name: "near top (y < 64) always shows",
      prevY: 70,
      y: 50,
      visible: false,
      expected: true,
    },
    {
      name: "scrolling down past threshold hides",
      prevY: 100,
      y: 120,
      visible: true,
      expected: false,
    },
    {
      name: "scrolling up past threshold shows",
      prevY: 200,
      y: 180,
      visible: false,
      expected: true,
    },
    {
      name: "jitter scrolling down under 8px keeps visible",
      prevY: 100,
      y: 105,
      visible: true,
      expected: true,
    },
    {
      name: "jitter scrolling up under 8px keeps hidden",
      prevY: 100,
      y: 95,
      visible: false,
      expected: false,
    },
    {
      name: "exactly 8px down is not enough to hide",
      prevY: 100,
      y: 108,
      visible: true,
      expected: true,
    },
    {
      name: "just over 8px down hides",
      prevY: 100,
      y: 109,
      visible: true,
      expected: false,
    },
    {
      name: "below top threshold y=64 uses scroll rules",
      prevY: 64,
      y: 80,
      visible: true,
      expected: false,
    },
  ];

  it.each(cases)("$name", ({ prevY, y, visible, expected }) => {
    expect(nextHeaderVisible(prevY, y, visible)).toBe(expected);
  });
});