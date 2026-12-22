import { describe, expect, it } from "vitest";
import { follows, kindOf, playable, position, setPosition, siblings, ways, type MediaInfo } from "./player";

const yes = () => true;
// A Chrome without HEVC: no AC-3 anywhere.
const chrome = (t: string) => !/ac-3|ec-3|hvc1/.test(t);
const of = (format: string, video: string | null, audio: string[], pixels = "yuv420p"): MediaInfo => ({
  convert: true, format, duration: 60, video: video ? { codec: video, pixels } : null,
  audio: audio.map((codec) => ({ codec, language: null, title: null })),
});
const kinds = (i: MediaInfo, can = chrome) => ways(i, can, can).map((s) => (s.file ? "file" : s.copy || "convert"));
const MP4 = "mov,mp4,m4a,3gp,3g2,mj2", MKV = "matroska,webm";

describe("ways to play", () => {
  it("prefers the file itself", () => {
    expect(kinds(of(MP4, "h264", ["aac"]))).toEqual(["file", "h264", "convert"]);
    expect(kinds(of(MKV, "vp9", ["opus"]))).toEqual(["file", "convert"]);
    expect(kinds(of("mp3", null, ["mp3"]))).toEqual(["file", "convert"]);
  });
  it("keeps the picture when only the sound or the box is wrong", () => {
    expect(kinds(of(MP4, "h264", ["ac3"]))).toEqual(["h264", "convert"]);
  });
  it("converts what the browser can't show", () => {
    expect(kinds(of("avi", "mpeg4", ["mp3"]))).toEqual(["convert"]);
    expect(kinds(of(MKV, "hevc", ["aac"], "yuv420p10le"))).toEqual(["convert"]);
    expect(kinds(of(MKV, "hevc", ["dts"], "yuv420p10le"), yes)).toEqual(["hevc", "convert"]);
    expect(kinds(of(MP4, "h264", ["aac"], "yuv420p10le"))).toEqual(["convert"]);
    expect(kinds(of("asf", null, ["wmav2"]))).toEqual(["convert"]);
  });
  it("tries the file when the server can't look inside", () => {
    expect(kinds({ convert: false })).toEqual(["file"]);
    expect(kinds({ convert: true, video: null, audio: [] })).toEqual([]);
  });
  it("is offered for video and audio only", () => {
    expect(["a.mkv", "b.MP3", "c.iso", "d.html"].map(playable)).toEqual([true, true, false, false]);
  });
});

describe("what comes next", () => {
  it("keeps to the folder and the kind, in natural order", () => {
    const f = (path: string) => ({ hash: path, name: path.split("/").pop()!, path });
    const all = ["/a/e10.mkv", "/a/e2.mkv", "/a/e2.srt", "/b/e3.mkv", "/a/x.mp3"].map(f);
    expect(siblings(all, "/a/e10.mkv").map((x) => x.hash)).toEqual(["/a/e2.mkv", "/a/e10.mkv"]);
    expect(siblings(all, "gone")).toEqual([]);
  });
  it("goes on with a series, not with any other film", () => {
    expect(follows("Show S01E09 One.mkv", "Show S01E10 Two.avi")).toBe(true);
    expect(follows("Show 1x10.mkv", "show 2x01.mkv")).toBe(true);
    expect(follows("Show S01E10.mkv", "Show S01E09.mkv")).toBe(false);
    expect(follows("Alien.mkv", "Brazil.mkv")).toBe(false);
    expect(follows("300.mkv", "2012.mkv")).toBe(false);
  });
  it("remembers the middle of long files only", () => {
    setPosition("a", 1000.7, 5000);
    setPosition("b", 100, 200);
    expect([position("a"), position("b")]).toEqual([1000, 0]);
    setPosition("a", 4990, 5000);
    expect(position("a")).toBe(0);
  });
  it("knows what it can show", () => {
    expect(["a.JPG", "b.pdf", "c.nfo", "d.rar", "e.svg", "f.exe", "g"].map(kindOf)).toEqual(["image", "pdf", "text", "archive", null, null, null]);
  });
});
