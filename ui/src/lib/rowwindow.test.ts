import { describe, expect, it } from "vitest";
import { rowWindow } from "./rowwindow";

describe("rowWindow", () => {
  it("renders short tables whole", () => expect(rowWindow(50, 9999, 500, 40)).toEqual({ start: 0, end: 50, before: 0, after: 0 }));
  it("renders what is on screen plus the margin", () => {
    const w = rowWindow(10_000, 4000, 800, 40);
    expect([w.start, w.end]).toEqual([80, 140]);
    expect(w.before + (w.end - w.start) * 40 + w.after).toBe(400_000);
  });
  it("stays in bounds above and below the table", () => {
    expect(rowWindow(1000, -500, 300, 40)).toMatchObject({ start: 0, end: 15 });
    expect(rowWindow(1000, 99_999, 300, 40)).toMatchObject({ start: 1000, end: 1000, after: 0 });
  });
});
