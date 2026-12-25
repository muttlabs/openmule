// What only the desktop app can do: the system folder picker, and opening files it downloaded.
import { conn } from "./api";
import { confirmIt } from "./ask.svelte";
import { t } from "./i18n";

type Win = { __TAURI_INTERNALS__?: { invoke(cmd: string, args?: unknown): Promise<unknown> }; __OPENMULE_URL__?: string };
const w = window as Win;

/** Only for the openmule on this computer: its paths mean nothing to a remote one, and the other way round. */
export const local = !!w.__TAURI_INTERNALS__ && (!conn.url || conn.url === w.__OPENMULE_URL__);

const invoke = (cmd: string, args: unknown) => w.__TAURI_INTERNALS__!.invoke(cmd, args);

export async function pickFolder(): Promise<string | null> {
  return ((await invoke("plugin:dialog|open", { options: { directory: true } })) as string | null) ?? null;
}
export const openPath = (path: string) => invoke("plugin:opener|open_path", { path });

/** Extensions that run code when opened (as in the engine's trust module). */
const PROGRAMS = new Set(["exe", "com", "scr", "pif", "bat", "cmd", "msi", "vbs", "vbe", "js", "jse", "wsf", "wsh",
  "ps1", "hta", "cpl", "lnk", "jar", "app", "dmg", "pkg", "apk", "deb", "rpm", "appimage", "sh", "run"]);
export const isProgram = (name: string) => PROGRAMS.has(name.split(".").pop()?.toLowerCase() ?? "");

/** Opens a downloaded file, asking first when it is a program: file sharing spreads malware that way. */
export async function openFile(path: string) {
  const name = path.split(/[\\/]/).pop() ?? path;
  if (isProgram(name) && !(await confirmIt({
    title: t("Open this program?"),
    body: t("“{name}” is a program, and programs from file sharing can carry malware. Open it only if you trust where it came from.", { name }),
    ok: t("Open"),
  }))) return;
  await openPath(path);
}
/** Installs the latest release and restarts; `false` when there is nothing newer. */
export const installUpdate = () => invoke("install_update", {}) as Promise<boolean>;
/** Whether the system opens openmule (in the tray) when the user signs in. */
export const atSignIn = {
  get: () => invoke("plugin:autostart|is_enabled", {}) as Promise<boolean>,
  set: (on: boolean) => invoke(`plugin:autostart|${on ? "enable" : "disable"}`, {}),
};
export const restart = () => invoke("restart", {});
export const reveal = (path: string) => invoke("plugin:opener|reveal_item_in_dir", { paths: [path] });
