// Client for the openmuled REST API (/api/v1). The same bundle runs served by the
// daemon (same origin) or inside the desktop shell pointed at a remote daemon.
import type { EngineEvent } from "./types";
import { t } from "./i18n";

const KEY_URL = "openmule.url";
const KEY_TOKEN = "openmule.token";
const KEY_SAVED = "openmule.connections";

/** A remembered openmule to connect to (this computer's, a NAS, a seedbox…). */
export interface Connection { name: string; url: string; token: string }

export const conn = {
  /** Base URL of the daemon; empty means the page's own origin. The desktop app injects
   * the address of its embedded engine as `window.__OPENMULE_URL__`. */
  get url(): string {
    return localStorage.getItem(KEY_URL) || (window as { __OPENMULE_URL__?: string }).__OPENMULE_URL__ || "";
  },
  get token(): string { return localStorage.getItem(KEY_TOKEN) ?? ""; },
  save(url: string, token: string) {
    localStorage.setItem(KEY_URL, url.replace(/\/+$/, ""));
    localStorage.setItem(KEY_TOKEN, token);
  },
  get saved(): Connection[] {
    try { return JSON.parse(localStorage.getItem(KEY_SAVED) ?? "[]"); } catch { return []; }
  },
  remember(c: Connection) {
    const list = this.saved.filter((x) => x.name !== c.name);
    localStorage.setItem(KEY_SAVED, JSON.stringify([...list, { ...c, url: c.url.replace(/\/+$/, "") }]));
  },
  forget(name: string) {
    localStorage.setItem(KEY_SAVED, JSON.stringify(this.saved.filter((x) => x.name !== name)));
  },
  /** Switch to another openmule; reloads so every view starts clean. */
  use(c: Pick<Connection, "url" | "token">) {
    this.save(c.url, c.token);
    location.reload();
  },
};

export class ApiError extends Error {
  constructor(public status: number, message: string) { super(message); }
}

export async function api<T = unknown>(method: string, path: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = {};
  if (conn.token) headers.Authorization = `Bearer ${conn.token}`;
  const file = body instanceof Blob;
  if (body !== undefined && !file) headers["Content-Type"] = "application/json";
  let res: Response;
  try {
    res = await fetch(`${conn.url}/api/v1${path}`, {
      method, headers, body: body === undefined ? undefined : file ? body : JSON.stringify(body),
    });
  } catch {
    throw new ApiError(0, t("Cannot reach openmule. Is it running?"));
  }
  const text = await res.text();
  const data = text ? JSON.parse(text) : null;
  if (!res.ok) throw new ApiError(res.status, data?.error ? t(data.error) : `HTTP ${res.status}`);
  return data as T;
}

export const get = <T>(path: string) => api<T>("GET", path);
export const post = <T>(path: string, body: unknown = {}) => api<T>("POST", path, body);
export const del = <T>(path: string) => api<T>("DELETE", path);
export const put = <T>(path: string, body: unknown) => api<T>("PUT", path, body);

/** Address of a file's contents, for elements that can't send the token in a header. */
export function mediaUrl(path: string, params: Record<string, string | number> = {}): string {
  const q = new URLSearchParams(Object.entries(params).map(([k, v]) => [k, String(v)]));
  if (conn.token) q.set("token", conn.token);
  return `${conn.url}/api/v1${path}${q.size ? `?${q}` : ""}`;
}

/** Live engine events over SSE; reconnects by itself. Returns a stop function. */
export function events(on: (e: EngineEvent) => void, opened?: () => void): () => void {
  const q = conn.token ? `?token=${encodeURIComponent(conn.token)}` : "";
  const es = new EventSource(`${conn.url}/api/v1/events${q}`);
  // Also after a reconnect: what changed meanwhile was not sent.
  if (opened) es.onopen = opened;
  es.onmessage = (m) => {
    try { on(JSON.parse(m.data)); } catch { /* ignore malformed */ }
  };
  return () => es.close();
}
