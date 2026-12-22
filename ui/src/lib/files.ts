// What can be done with files that are on openmule's machine, from the browser.
import { api, conn, mediaUrl, post } from "./api";
import { askText, confirmIt } from "./ask.svelte";
import { copy } from "./format";
import { lang, t } from "./i18n";
import type { MenuItem } from "./menu.svelte";
import { pickServerFolder } from "./picker.svelte";
import { act, toast } from "./state.svelte";
import type { Config } from "./types";

type File = { hash: string; name: string };

/** Hands the file to the browser's downloads; several go as one ZIP. */
export function save(files: File[]) {
  const a = document.createElement("a");
  a.href = files.length === 1 ? mediaUrl(`/media/${files[0].hash}`, { download: "" })
    : mediaUrl("/media/zip", { hashes: files.map((f) => f.hash).join(",") });
  a.click();
}

async function share(f: File, hours: number) {
  const r = await act(() => post<{ path: string; until: number }>(`/media/${f.hash}/link`, { hours }));
  if (!r) return;
  const link = `${conn.url || location.origin}${r.path}`;
  const until = new Date(r.until * 1000).toLocaleString(lang, { dateStyle: "medium", timeStyle: "short" });
  // Copied from a second click: browsers refuse it after the wait for the answer.
  if (await confirmIt({ title: t("Temporary link"), danger: false, ok: t("Copy link"), no: t("Close"),
    body: `${link}\n\n${t("Whoever has it can get this file, without a password, until {date}. It also opens in VLC or on a TV.", { date: until })}` }))
    await act(() => copy(link), t("Link copied"));
}

export const shareMenu = (f: File): MenuItem[] => [
  { header: t("Temporary link") },
  { label: t("For one hour"), icon: "key", run: () => share(f, 1) },
  { label: t("For one day"), icon: "key", run: () => share(f, 24) },
  { label: t("For one week"), icon: "key", run: () => share(f, 24 * 7) },
];

export async function rename(f: File) {
  const name = (await askText({ title: t("Rename"), text: f.name, ok: t("Rename") }))?.trim();
  if (name && name !== f.name) await act(() => api("PUT", `/library/${f.hash}/file`, { name }), t("Renamed"));
}

/** One after another: they may be big copies to another disk. */
async function each(files: File[], fn: (f: File) => Promise<unknown>, done: string) {
  await act(async () => { for (const f of files) await fn(f); }, done);
}

export async function move(files: File[], cfg: Config) {
  const roots = [cfg.incoming_dir, ...cfg.shared_dirs, ...cfg.categories.map((c) => c.incoming_dir)].filter(Boolean);
  const folder = await pickServerFolder([...new Set(roots)]);
  if (!folder) return;
  toast(t("Moving…"));
  await each(files, (f) => api("PUT", `/library/${f.hash}/file`, { folder }), t("Moved"));
}

export async function remove(files: File[]): Promise<boolean> {
  const one = files.length === 1;
  if (!(await confirmIt({ title: one ? t("Delete “{name}”?", { name: files[0].name }) : t("Delete {n} files?", { n: files.length }),
    body: t("It is erased from the disk of the machine running openmule. This can't be undone."), ok: t("Delete") }))) return false;
  await each(files, (f) => api("DELETE", `/library/${f.hash}/file`), t("Deleted"));
  return true;
}
