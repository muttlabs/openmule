import { beforeAll, describe, expect, it } from "vitest";

let t: typeof import("./i18n").t;
beforeAll(async () => {
  localStorage.setItem("openmule.lang", "es");
  ({ t } = await import("./i18n"));
});

describe("i18n", () => {
  it("translates keys and fills placeholders", () => {
    expect(t("Search")).toBe("Buscar");
    expect(t("Forget {name}", { name: "home" })).toBe("Olvidar home");
    expect(t("{n} files shared", { n: 3 })).toBe("3 archivos compartidos");
  });

  it("leaves unknown text and placeholders alone", () => {
    expect(t("Not a key")).toBe("Not a key");
    expect(t("Not a key {x}", { y: 1 })).toBe("Not a key {x}");
  });

  it("matches engine messages against template keys", () => {
    expect(t("Downloading ubuntu.iso")).toBe("Descargando ubuntu.iso");
    expect(t("Paused a b c.mkv")).toBe("a b c.mkv en pausa");
    // Values that are keys themselves are translated too.
    expect(t("Using “Search”")).toBe("Usando «Buscar»");
  });
});
