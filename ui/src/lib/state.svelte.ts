// App-wide reactive state: polled status, live events, toasts and the current view.
import { ApiError, events, get, post } from "./api";
import type { Download, EngineEvent, Status, Uploads } from "./types";
import { t } from "./i18n";
import { confirmIt } from "./ask.svelte";

export type View = "transfers" | "search" | "library" | "people" | "network" | "stats" | "settings";
const VIEWS: View[] = ["transfers", "search", "library", "people", "network", "stats", "settings"];

interface Toast { id: number; text: string; error: boolean }

/** The sidebar's transfer lists: download states plus the two upload lists. */
export type Filter = "all" | "active" | "queued" | "sources" | "paused" | "completed" | "uploading" | "waiting";

/** Which sidebar filter a download falls under (besides "all"). */
export function filterOf(d: Download): Filter {
  if (d.status === "complete") return "completed";
  if (d.status === "paused" || d.status === "error") return "paused";
  if (d.rate > 0 || d.status === "completing") return "active";
  return d.sources === 0 ? "sources" : "queued";
}

function viewFromHash(): View {
  const v = location.hash.replace(/^#\/?/, "").split("?")[0] as View;
  return VIEWS.includes(v) ? v : "transfers";
}

export const app = $state({
  view: viewFromHash(),
  status: null as Status | null,
  /** null until the first status call; false when the daemon asks for a token. */
  authorized: null as boolean | null,
  offline: false,
  toasts: [] as Toast[],
  /** A search typed into the top bar, handed to the Search view. */
  pendingSearch: "",
  /** Downloads and uploads, shared by the sidebar counts and the Transfers view. */
  downloads: [] as Download[],
  uploads: { active: [], waiting: [] } as Uploads,
  filter: "all" as Filter,
  /** Category filter: null for every category, "" for downloads without one. */
  category: null as string | null,
  /** Bumped by SSE events so views can refresh without waiting for their poll. */
  tick: 0,
  /** Bumped when a search opens or closes, or a saved search finds files: the Search
   * view then reads the list again. */
  searches: 0,
  /** A search to show when the Search view opens. */
  openSearch: null as number | null,
  /** Whose conversation the People view shows. */
  chat: null as { user: string; nick: string } | null,
  /** The latest result count a running search reported. */
  searchProgress: null as { id: number; results: number } | null,
});

/** `#/search?q=words` deep-links a search. */
function readHash() {
  app.view = viewFromHash();
  const q = new URLSearchParams(location.hash.split("?")[1] ?? "").get("q");
  if (q) app.pendingSearch = q;
}
readHash();
window.addEventListener("hashchange", readHash);

export function go(v: View) {
  location.hash = `/${v}`;
}

let toastId = 0;
export function toast(text: string, error = false) {
  const id = ++toastId;
  app.toasts.push({ id, text, error });
  setTimeout(() => (app.toasts = app.toasts.filter((t) => t.id !== id)), error ? 7000 : 4000);
}

export function fail(e: unknown) {
  toast(e instanceof Error ? e.message : String(e), true);
}

/** Runs an API action and reports its outcome as a toast. */
export async function act<T>(fn: () => Promise<T>, done?: string | ((r: T) => string)): Promise<T | undefined> {
  try {
    const r = await fn();
    if (done) toast(typeof done === "string" ? done : done(r));
    app.tick++;
    refreshLists();
    return r;
  } catch (e) {
    fail(e);
  }
}

/** Runs a download request; when the download validator objects (409: finished or
 *  cancelled before), asks the user and sends it again with `force`. */
export async function validated<T>(fn: (force: boolean) => Promise<T>): Promise<T> {
  try {
    return await fn(false);
  } catch (e) {
    if (e instanceof ApiError && e.status === 409
      && (await confirmIt({ title: e.message, body: t("Download it again anyway?"), ok: t("Download") })))
      return fn(true);
    throw e;
  }
}

/** Adds any link (file, server, server list, nodes list) or searches for text. */
export async function addOrSearch(input: string) {
  const text = input.trim();
  if (!text) return;
  if (/^(ed2k|magnet):/i.test(text) || /^https?:\/\/.+\.(met|dat)$/i.test(text)) {
    const lines = text.split(/\s+/).filter((l) => /^(ed2k|magnet|https?):/i.test(l));
    for (const link of lines) {
      await act(() => validated((force) => post<{ message: string }>("/links", { link, force })), (r) => t(r.message));
    }
  } else {
    app.pendingSearch = text;
    go("search");
  }
}

async function refreshStatus() {
  try {
    app.status = await get<Status>("/status");
    app.authorized = true;
    app.offline = false;
  } catch (e) {
    if (e instanceof ApiError && e.status === 401) app.authorized = false;
    else app.offline = true;
  }
}

export async function refreshLists() {
  try {
    [app.downloads, app.uploads] = await Promise.all([get<Download[]>("/downloads"), get<Uploads>("/uploads")]);
  } catch { /* the shell shows connection problems */ }
}

let stopEvents: (() => void) | null = null;

/** When the last event came: the rate event comes every second while the stream works. */
let lastEvent = 0;

function onEvent(e: EngineEvent) {
  lastEvent = Date.now();
  switch (e.type) {
    case "download_completed":
      toast(t("Download complete: {name}", { name: e.name }));
      notify(t("Download complete"), e.name);
      break;
    case "saved_search": {
      const msg = t(e.new === 1 ? "Saved search “{text}”: 1 new result" : "Saved search “{text}”: {n} new results", { text: e.text, n: e.new });
      toast(msg);
      notify(t("New search results"), msg);
      app.searches++;
      break;
    }
    case "message":
      // The open conversation shows it already.
      if (app.view === "people" && app.chat?.user === e.user && !document.hidden) break;
      toast(t("New message from {name}", { name: e.from }));
      notify(t("New message"), e.from);
      break;
    // Every 2 s while they change: no need to ask for them.
    case "transfers":
      app.downloads = e.downloads;
      app.uploads = e.uploads;
      return;
    case "stats":
      if (app.status) { app.status.download_rate = e.download_rate; app.status.upload_rate = e.upload_rate; }
      return;
    // Searches report every batch of results: only the Search view cares, and it needs
    // no request for them. Other views would reload their lists on each one, in every
    // open window.
    case "search":
      app.searchProgress = { id: e.id, results: e.results };
      return;
    case "search_opened":
    case "search_closed":
      app.searches++;
      return;
    case "log":
      if (e.level === "warn" || e.level === "error") toast(t(e.message), e.level === "error");
      break;
  }
  if (e.type === "server" || e.type === "kad" || e.type === "message" || e.type === "people") refreshStatus();
  if (e.type !== "log") app.tick++;
}

function notify(title: string, body: string) {
  if ("Notification" in window && Notification.permission === "granted" && document.hidden) {
    new Notification(title, { body, icon: "./favicon.svg" });
  }
}

let timer: ReturnType<typeof setInterval> | undefined;

export async function start() {
  clearInterval(timer);
  stopEvents?.();
  await refreshStatus();
  if (app.authorized === false) return;
  refreshLists();
  // A hidden window (another tab, minimised) skips the polls; events still arrive, and
  // it catches up as soon as it is shown.
  // Rates come with the events; the rest of the status changes slowly or sends an event.
  // The lists come with the events; polled only while those don't arrive.
  timer = setInterval(() => {
    if (document.hidden) return;
    refreshStatus();
    if (Date.now() - lastEvent > 5000) refreshLists();
  }, 2000);
  stopEvents = events(onEvent, refreshLists);
  if ("Notification" in window && Notification.permission === "default") {
    // Asked once, on the first user gesture, as browsers require.
    window.addEventListener("pointerdown", () => Notification.requestPermission(), { once: true });
  }
}

/** Polls `fn` every `ms` while mounted, and again whenever an event bumps `app.tick`. */
export function poll(fn: () => Promise<void>, ms = 1500): () => void {
  fn();
  const t = setInterval(() => { if (!document.hidden) fn(); }, ms);
  return () => clearInterval(t);
}

document.addEventListener("visibilitychange", () => {
  if (document.hidden || !app.authorized) return;
  refreshStatus();
  refreshLists();
  app.tick++; // views reload what they show
});
