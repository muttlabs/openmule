// How users give each other their user hash and address.

/** What a friend needs to add somebody: "user hash" or "user hash ip:port". */
export function parseContact(text: string): { user: string; address: string } | null {
  const m = /^\s*([0-9a-f]{32})(?:\s+(\d{1,3}(?:\.\d{1,3}){3}:\d{1,5}))?\s*$/i.exec(text);
  return m && { user: m[1].toLowerCase(), address: m[2] ?? "" };
}

/** Our own, with the address only when others can connect to it (High ID). */
export function myContact(s: { user_hash: string; tcp_port: number; server: { client_id: number; high_id: boolean } | null }): string {
  const id = s.server?.high_id ? s.server.client_id : 0;
  return id ? `${s.user_hash} ${[id & 255, (id >>> 8) & 255, (id >>> 16) & 255, id >>> 24].join(".")}:${s.tcp_port}` : s.user_hash;
}
