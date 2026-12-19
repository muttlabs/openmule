// What only the desktop app can do: the system folder picker, and opening files it downloaded.
import { conn } from "./api";

type Win = { __TAURI_INTERNALS__?: { invoke(cmd: string, args?: unknown): Promise<unknown> }; __OPENMULE_URL__?: string };
const w = window as Win;

/** Only for the openmule on this computer: its paths mean nothing to a remote one, and the other way round. */
export const local = !!w.__TAURI_INTERNALS__ && (!conn.url || conn.url === w.__OPENMULE_URL__);

const invoke = (cmd: string, args: unknown) => w.__TAURI_INTERNALS__!.invoke(cmd, args);

export async function pickFolder(): Promise<string | null> {
  return ((await invoke("plugin:dialog|open", { options: { directory: true } })) as string | null) ?? null;
}
export const openPath = (path: string) => invoke("plugin:opener|open_path", { path });
/** Installs the latest release and restarts; `false` when there is nothing newer. */
export const installUpdate = () => invoke("install_update", {}) as Promise<boolean>;
export const reveal = (path: string) => invoke("plugin:opener|reveal_item_in_dir", { paths: [path] });
