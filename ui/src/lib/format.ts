import { lang, t } from "./i18n";

const UNITS = ["B", "KB", "MB", "GB", "TB"];

export function bytes(n: number): string {
  let i = 0;
  while (n >= 1024 && i < UNITS.length - 1) { n /= 1024; i++; }
  const d = i === 0 ? 0 : n < 10 ? 2 : n < 100 ? 1 : 0;
  return `${n.toLocaleString(lang, { minimumFractionDigits: d, maximumFractionDigits: d })} ${UNITS[i]}`;
}

export const rate = (n: number) => (n > 0 ? `${bytes(n)}/s` : "–");

export function duration(secs: number): string {
  if (secs < 60) return t("under a minute");
  const m = Math.round(secs / 60);
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  if (h < 48) return `${h} h ${m % 60} min`;
  return t("{n} days", { n: Math.round(h / 24) });
}

const TYPES: Record<string, [string, string]> = {
  video: ["video", "avi mkv mp4 m4v mov wmv flv webm mpg mpeg ogm ts vob"],
  audio: ["audio", "mp3 flac ogg opus wav m4a aac wma ape"],
  disk: ["disk", "iso img bin cue nrg dmg"],
  doc: ["doc", "pdf epub mobi doc docx txt odt rtf cbr cbz djvu"],
  archive: ["archive", "zip rar 7z gz bz2 xz tar tgz"],
};

/** File-type badge: [css class, short label]. */
export function ftype(name: string): [string, string] {
  const ext = name.includes(".") ? name.split(".").pop()!.toLowerCase() : "";
  for (const [cls, exts] of Object.values(TYPES)) {
    if (exts.split(" ").includes(ext)) return [cls, ext.toUpperCase().slice(0, 4)];
  }
  return ["archive", ext ? ext.toUpperCase().slice(0, 4) : "FILE"];
}

export async function copy(text: string): Promise<void> {
  // Plain HTTP, as on most NAS, has no clipboard API: the old way still works there.
  if (navigator.clipboard) return navigator.clipboard.writeText(text);
  const box = document.createElement("textarea");
  box.value = text;
  (document.querySelector("dialog[open]") ?? document.body).append(box); // behind a dialog nothing gets the focus
  box.select();
  const ok = document.execCommand("copy");
  box.remove();
  if (!ok) throw new Error(t("The browser did not let openmule copy."));
}

/** A country's flag from its two-letter code ("" for none), e.g. "ES" → 🇪🇸. */
export function flag(cc: string): string {
  return /^[A-Z]{2}$/.test(cc) ? String.fromCodePoint(...[...cc].map((c) => 0x1f1a5 + c.charCodeAt(0))) : "";
}
