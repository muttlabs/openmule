import { beforeAll, describe, expect, it } from "vitest";

let f: typeof import("./format");
beforeAll(async () => {
  localStorage.setItem("openmule.lang", "en");
  f = await import("./format");
});

describe("format", () => {
  it("flag turns a country code into its emoji", () => {
    expect(f.flag("ES")).toBe("🇪🇸");
    expect(f.flag("")).toBe("");
    expect(f.flag("zz1")).toBe("");
  });
  it("bytes picks a unit and precision", () => {
    expect(f.bytes(0)).toBe("0 B");
    expect(f.bytes(1023)).toBe("1,023 B");
    expect(f.bytes(1024)).toBe("1.00 KB");
    expect(f.bytes(15 * 1024 * 1024)).toBe("15.0 MB");
    expect(f.bytes(700 * 1024 ** 3)).toBe("700 GB");
    expect(f.bytes(5 * 1024 ** 5)).toBe("5,120 TB");
  });

  it("rate shows a dash when idle", () => {
    expect(f.rate(0)).toBe("–");
    expect(f.rate(2048)).toBe("2.00 KB/s");
  });

  it("duration rounds to readable units", () => {
    expect(f.duration(30)).toBe("under a minute");
    expect(f.duration(90)).toBe("2 min");
    expect(f.duration(3 * 3600 + 5 * 60)).toBe("3 h 5 min");
    expect(f.duration(5 * 86400)).toBe("5 days");
  });

  it("ftype maps extensions to badges", () => {
    expect(f.ftype("movie.MKV")).toEqual(["video", "MKV"]);
    expect(f.ftype("song.flac")).toEqual(["audio", "FLAC"]);
    expect(f.ftype("disc.iso")).toEqual(["disk", "ISO"]);
    expect(f.ftype("book.epub")).toEqual(["doc", "EPUB"]);
    expect(f.ftype("data.parquet")).toEqual(["archive", "PARQ"]);
    expect(f.ftype("README")).toEqual(["archive", "FILE"]);
  });
});
