// Client for the openmuled REST API (/api/v1). The same bundle runs served by the
// daemon (same origin) or inside the desktop shell pointed at a remote daemon.
import type { EngineEvent } from "./types";

const KEY_URL = "openmule.url";
const KEY_TOKEN = "openmule.token";

export const conn = {
  /** Base URL of the daemon; empty means the page's own origin. */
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
};

export class ApiError extends Error {
  constructor(public status: number, message: string) { super(message); }
}

export async function api<T = unknown>(method: string, path: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = {};
  if (conn.token) headers.Authorization = `Bearer ${conn.token}`;
  if (body !== undefined) headers["Content-Type"] = "application/json";
  let res: Response;
  try {
    res = await fetch(`${conn.url}/api/v1${path}`, {
      method, headers, body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ApiError(0, "Cannot reach openmule. Is it running?");
  }
  const text = await res.text();
  const data = text ? JSON.parse(text) : null;
  if (!res.ok) throw new ApiError(res.status, data?.error ?? `HTTP ${res.status}`);
  return data as T;
}

export const get = <T>(path: string) => api<T>("GET", path);
export const post = <T>(path: string, body: unknown = {}) => api<T>("POST", path, body);
export const del = <T>(path: string) => api<T>("DELETE", path);
export const put = <T>(path: string, body: unknown) => api<T>("PUT", path, body);

/** Live engine events over SSE; reconnects by itself. Returns a stop function. */
export function events(on: (e: EngineEvent) => void): () => void {
  const q = conn.token ? `?token=${encodeURIComponent(conn.token)}` : "";
  const es = new EventSource(`${conn.url}/api/v1/events${q}`);
  es.onmessage = (m) => {
    try { on(JSON.parse(m.data)); } catch { /* ignore malformed */ }
  };
  return () => es.close();
}
