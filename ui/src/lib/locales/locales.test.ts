import { describe, expect, it } from "vitest";

// Every translation must keep its key's placeholders, or values silently vanish.
const locales = import.meta.glob<{ default: Record<string, string> }>("./*.ts", { eager: true });
const holes = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

describe.each(Object.entries(locales))("%s", (_, mod) => {
  it("keeps every placeholder", () => {
    for (const [k, v] of Object.entries(mod.default)) {
      expect(holes(v), k).toEqual(holes(k));
      expect(v.trim(), k).not.toBe("");
    }
  });
});
