// How to play a file in this browser: as it is when it can, else converted by the server.
import { ftype } from "./format";
import { lang, t } from "./i18n";
import type { Download } from "./types";

export interface MediaInfo {
  /** Whether the server has ffmpeg; without it nothing else is known. */
  convert: boolean;
  format?: string | null; duration?: number | null;
  bitrate?: number | null;
  video?: { codec: string; pixels: string | null; width?: number; height?: number } | null;
  audio?: { codec: string; channels?: number; language: string | null; title: string | null }[];
  /** Inside the file (`track`) or in one next to it (`file`). */
  subtitles?: { track?: number; file?: string; language?: string | null; title?: string | null }[];
}
/** One way to play it: the file itself, or the server's stream of the given type. */
export type Step = { file: true } | { file: false; type: string; copy: "" | "h264" | "hevc" };

const PART = 9_728_000;
/** Seconds until a file of `duration` seconds plays to the end without waiting for data, if it
 * keeps arriving in order at this speed. Null when that can't be told. */
export function playableIn(d: Pick<Download, "size" | "parts" | "rate" | "preview">, duration: number): number | null {
  if (!d.preview || !(d.rate > 0) || !(duration > 0)) return null;
  const rate = d.rate * 0.8; // some room for dips
  const last = d.parts.length - 1;
  const bytes = (i: number) => (i === last ? d.size - last * PART : PART);
  let missing = 0, wait = 0;
  // The first and last parts come first: players need both to start.
  for (const i of new Set([0, last, ...d.parts.split("").keys()])) {
    if (d.parts[i] === "#") continue;
    missing += bytes(i); // a part half here counts whole: it can't be used yet
    const needed = i === last ? 0 : (i * PART / d.size) * duration;
    wait = Math.max(wait, missing / rate - needed);
  }
  return wait;
}

export type Kind = "video" | "audio" | "image" | "pdf" | "text" | "archive";
const OTHER: Record<string, Kind> = { pdf: "pdf" };
for (const e of "jpg jpeg png gif webp avif bmp".split(" ")) OTHER[e] = "image";
for (const e of "txt nfo md log srt vtt sub ass ssa cue m3u csv json xml html htm ini".split(" ")) OTHER[e] = "text";
for (const e of "zip rar cbz cbr epub".split(" ")) OTHER[e] = "archive";

/** How the viewer shows a file; null if it can't. */
export function kindOf(name: string): Kind | null {
  const type = ftype(name)[0];
  if (type === "video" || type === "audio") return type;
  return OTHER[name.split(".").pop()!.toLowerCase()] ?? null;
}
/** Plays, so it can be seen before all of it is here. */
export const playable = (name: string) => ["video", "audio"].includes(kindOf(name) ?? "");

type Item = { hash: string; name: string; path: string };
const folder = (p: string) => p.replace(/[\\/][^\\/]*$/, "");
const natural = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

/** The files of the same kind in the same folder, 2 before 10. */
export function siblings<T extends Item>(files: T[], hash: string): T[] {
  const me = files.find((f) => f.hash === hash);
  if (!me) return [];
  return files.filter((f) => folder(f.path) === folder(me.path) && kindOf(f.name) === kindOf(me.name))
    .sort((a, b) => natural.compare(a.name, b.name));
}

/** Whether `b` is a later episode of `a`'s series: the same words up to a higher number. */
export function follows(a: string, b: string): boolean {
  const split = (s: string) => s.toLowerCase().match(/\d+|\D+/g) ?? [];
  const x = split(a), y = split(b);
  const i = x.findIndex((w, n) => w !== y[n]);
  return i > 0 && Number(y[i]) > Number(x[i]) && /\p{L}/u.test(x.slice(0, i).join(""));
}

const KEY = "openmule.positions";
function positions(): Record<string, number> {
  try { return JSON.parse(localStorage.getItem(KEY) ?? "{}"); } catch { return {}; }
}
export const position = (hash: string) => positions()[hash] ?? 0;
/** Remembers where a long file was left (in this browser); its start and end don't count. */
export function setPosition(hash: string, at: number, duration: number) {
  const all = positions();
  delete all[hash];
  if (duration > 600 && at > 30 && at < duration * 0.95) all[hash] = Math.floor(at);
  localStorage.setItem(KEY, JSON.stringify(Object.fromEntries(Object.entries(all).slice(-200))));
}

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

let languageNames: Intl.DisplayNames | undefined;
/** "Spanish · Commentary"; a number when nothing is known (unless `number` is off). */
export function trackName(a: { language?: string | null; title?: string | null }, n: number, number = true): string {
  languageNames ??= new Intl.DisplayNames([lang], { type: "language" });
  // A subtitle file's own label is often just the code: Film.es.srt.
  const name = (code?: string | null) => {
    try { return code && code !== "und" && /^[a-z]{2,3}$/i.test(code) ? languageNames!.of(code) ?? "" : ""; } catch { return ""; }
  };
  return [name(a.language), name(a.title) || a.title].filter(Boolean).join(" · ") || (number ? t("Track {n}", { n: n + 1 }) : "");
}
