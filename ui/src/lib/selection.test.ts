import { describe, expect, it } from "vitest";
import { Selection } from "./selection";

const order = ["a", "b", "c", "d", "e"];
const keys = (s: Selection) => order.filter((k) => s.keys.has(k));

describe("Selection", () => {
  it("picks one, adds with Ctrl/Cmd, ranges with Shift", () => {
    const s = new Selection();
    s.click({}, "b", order);
    expect(keys(s)).toEqual(["b"]);
    s.click({ metaKey: true }, "d", order);
    expect(keys(s)).toEqual(["b", "d"]);
    s.click({ ctrlKey: true }, "b", order);
    expect(keys(s)).toEqual(["d"]);
    // From the last click (b), backwards too; a plain Shift range replaces the rest.
    s.click({ shiftKey: true }, "a", order);
    expect(keys(s)).toEqual(["a", "b"]);
    s.click({ shiftKey: true }, "e", order);
    expect(keys(s)).toEqual(["b", "c", "d", "e"]);
  });

  it("adds a range with Shift+Ctrl and keeps only shown rows", () => {
    const s = new Selection();
    s.click({}, "a", order);
    s.click({ ctrlKey: true }, "d", order);
    s.click({ shiftKey: true, ctrlKey: true }, "e", order);
    expect(keys(s)).toEqual(["a", "d", "e"]);
    expect(s.picked(["e", "x", "a"], (k) => k)).toEqual(["e", "a"]);
    s.all(order, true);
    expect(keys(s)).toEqual(order);
    s.clear();
    expect(keys(s)).toEqual([]);
  });
});
