import { describe, expect, it } from "vitest";
import { playable, ways, type MediaInfo } from "./player";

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
