// The desktop app can show the system folder picker; a browser cannot hand out real paths.
import { conn } from "./api";

type Win = { __TAURI_INTERNALS__?: { invoke(cmd: string, args?: unknown): Promise<unknown> }; __OPENMULE_URL__?: string };
const w = window as Win;

/** Only for the openmule on this computer: a path picked here means nothing to a remote one. */
export const canPick = !!w.__TAURI_INTERNALS__ && (!conn.url || conn.url === w.__OPENMULE_URL__);

export async function pickFolder(): Promise<string | null> {
  return ((await w.__TAURI_INTERNALS__?.invoke("plugin:dialog|open", { options: { directory: true } })) as string | null) ?? null;
}
