// How to play a file in this browser: as it is when it can, else converted by the server.
import { ftype } from "./format";

export interface MediaInfo {
  /** Whether the server has ffmpeg; without it nothing else is known. */
  convert: boolean;
  format?: string | null; duration?: number | null;
  video?: { codec: string; pixels: string | null } | null;
  audio?: { codec: string; language: string | null; title: string | null }[];
}
/** One way to play it: the file itself, or the server's stream of the given type. */
export type Step = { file: true } | { file: false; type: string; copy: "" | "h264" | "hevc" };

export const playable = (name: string) => ["video", "audio"].includes(ftype(name)[0]);

// Codec names as ffprobe gives them → as browsers ask for them. High levels on purpose: a
// browser that plays those plays the lower ones.
const CODECS: Record<string, string> = {
  h264: "avc1.640029", hevc: "hvc1.2.4.L150.B0", av1: "av01.0.08M.10", vp8: "vp8", vp9: "vp09.00.41.08",
  aac: "mp4a.40.2", mp3: "mp3", ac3: "ac-3", eac3: "ec-3", opus: "opus", vorbis: "vorbis", flac: "flac",
};
const eightBit = (v: { pixels: string | null }) => v.pixels === "yuv420p" || v.pixels === "yuvj420p";

function fileType({ format, video, audio = [] }: MediaInfo): string | null {
  const kind = video ? "video" : "audio";
  if (!video && ["mp3", "flac", "wav"].includes(format ?? "")) return `audio/${format === "mp3" ? "mpeg" : format}`;
  const box = format?.includes("mp4") ? "mp4" : format?.includes("webm") ? "webm" : format === "ogg" ? "ogg" : null;
  const codecs = [video?.codec, audio[0]?.codec].filter((c) => c != null).map((c) => CODECS[c]);
  if (!box || codecs.some((c) => !c) || (video?.codec === "h264" && !eightBit(video))) return null;
  // Matroska reaches us as "matroska,webm": browsers only promise WebM's own codecs in it.
  return `${kind}/${box}; codecs="${codecs.join(", ")}"`;
}

/** The ways worth trying, best first. */
export function ways(i: MediaInfo, plays: (type: string) => boolean, streams: (type: string) => boolean): Step[] {
  if (!i.convert) return [{ file: true }];
  if (!i.video && !i.audio?.length) return [];
  const out: Step[] = [];
  const own = fileType(i);
  if (own && plays(own)) out.push({ file: true });
  const sound = i.audio?.length ? [CODECS.aac] : [];
  const add = (copy: "" | "h264" | "hevc", video?: string) => {
    const type = `${i.video ? "video" : "audio"}/mp4; codecs="${[video, ...sound].filter(Boolean).join(", ")}"`;
    if (streams(type)) out.push({ file: false, type, copy });
  };
  if (!i.video) add("");
  else {
    if (i.video.codec === "h264" && eightBit(i.video)) add("h264", CODECS.h264);
    if (i.video.codec === "hevc") add("hevc", CODECS.hevc);
    add("", CODECS.h264);
  }
  return out;
}
