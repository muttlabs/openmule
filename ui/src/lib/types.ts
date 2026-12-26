// Mirrors the JSON of openmule-core's API views (crates/openmule-core/src/lib.rs).

export interface Issue { code: string; message: string; fix: string }
export interface ConnectedServer {
  address: string; name: string; client_id: number; high_id: boolean;
  flags: number; users: number; files: number;
}
export interface KadStatus { enabled: boolean; connected: boolean; firewalled: boolean; udp_firewalled: boolean; contacts: number; alive: number }
export interface Status {
  version: string; nick: string; user_hash: string; tcp_port: number; udp_port: number;
  server: ConnectedServer | null; server_connecting: boolean; kad: KadStatus;
  download_rate: number; upload_rate: number; downloaded_total: number; uploaded_total: number;
  shared_files: number; downloads: number; connections: number; issues: Issue[];
  /** Chat messages nobody read yet. */
  unread: number;
  update: { version: string; url: string } | null;
  /** Bytes left where downloads go. */
  disk_free: number | null;
  ipv6: { address: string | null; advertised: boolean; state: Ipv6State };
  /** The profile the schedule has in force, and the time it goes by ("HH:MM"). */
  scheduled: string | null; clock: string;
}
/** Traffic as [downloaded, uploaded] by program and by country code. */
export interface Counters {
  downloaded: number; uploaded: number; completed: number; seconds: number; peak_down: number; peak_up: number;
  clients: Record<string, [number, number]>; countries: Record<string, [number, number]>;
}
export interface Stats { since: number; session: Counters; all: Counters; graphs: { every: number; points: [number, number][] }[] }
export type Outcome = "ok" | "bad" | "unknown";
export interface Diagnosis { verdict: string; outcome: Outcome; checks: { name: string; outcome: Outcome; detail: string }[]; fixes: string[] }
export type Ipv6State = "off" | "no_address" | "never" | "always" | "unreachable" | "verified_by_server" | "verified_by_peer" | "waiting" | "unverified";
export type DlStatus = "downloading" | "paused" | "completing" | "complete" | "error";
export type SourceState = "idle" | "connecting" | "asking" | "queued" | "downloading" | "no_needed_parts" | "failed";
export interface SourceView { address: string; country: string; state: SourceState; software: string; queue_rank: number; available_parts: number | null;
  /** User hash, once known. */
  user: string | null }
export interface Download {
  hash: string; name: string; size: number; completed: number; progress: number; status: DlStatus;
  rate: number; eta_secs: number | null; sources: number; active_sources: number; queued_sources: number;
  /** One char per part: '#' complete, '-' partly downloaded, ' ' missing. */
  parts: string; corrupted_parts: number; error: string | null; link: string; hint: string | null;
  priority: Priority; priority_now: Priority; preview: boolean; category: string;
  /** The finished file, once complete. */
  path: string | null;
  source_list?: SourceView[];
}
export interface SearchResult {
  hash: string; name: string; size: number; sources: number; complete_sources: number; file_type: string;
  artist?: string | null; album?: string | null; title?: string | null; length?: number | null;
  bitrate?: number | null; codec?: string | null; known: boolean;
  /** Whether it looks like a fake, and why. */
  trust: Trust; trust_reasons: TrustReason[];
  /** New since the previous run of the saved search. */
  new: boolean;
}
export type Trust = "ok" | "suspicious" | "fake";
export type TrustReason = "disguised_program" | "risky_type" | "too_small" | "many_names" | "rated_fake";
export interface SavedSearch {
  text: string; type?: string | null; min_size?: number | null; max_size?: number | null; extension?: string | null;
  network: string; every_hours: number;
}
export interface SavedSearchView extends SavedSearch { search_id: number | null; running: boolean; new: number; last_run_secs: number | null }
export interface Search { id: number; text: string; running: boolean; more: boolean; asked: SavedSearch; results: SearchResult[];
  /** The files one user shares, not a search of the network. */
  user: boolean }
export interface SearchSummary { id: number; text: string; results: number }
export type Priority = "very_low" | "low" | "normal" | "high" | "very_high" | "auto";
export interface SharedFile {
  hash: string; name: string; size: number; uploaded: number; requests: number; accepted: number; link: string;
  rating: number; comment: string; priority: Priority; priority_now: Priority; path: string;
}
export interface Note { by: string; name: string; rating: number; comment: string }
export interface Upload {
  nick: string; software: string; address: string; country: string; file: string; file_name: string;
  transferred: number; waiting_secs: number; rank: number;
  user: string;
}
export interface FriendView { user: string; nick: string; address: string; connected: boolean; last_seen: number; slot: boolean }
export interface ChatLine { time: number; from: "me" | "them" | "note"; text: string; /** A captcha to solve (BMP, base64). */ image?: string }
export interface ChatView { user: string; nick: string; connected: boolean; unread: number; lines: ChatLine[] }
export interface People { friends: FriendView[]; chats: ChatView[] }
export interface Uploads { active: Upload[]; waiting: Upload[] }
export interface Server { address: string; name: string; description: string; users: number; files: number; failures: number; connected: boolean }
export interface LogEntry { time: number; level: string; message: string }
export interface Config {
  nick: string; tcp_port: number; udp_port: number; data_dir: string; temp_dir: string; incoming_dir: string;
  shared_dirs: string[]; max_upload_kbps: number; max_download_kbps: number; speed_sense: boolean; upload_slots: number;
  max_connections: number; obfuscation: boolean; require_obfuscation: boolean; auto_connect: boolean; kad: boolean; upnp: boolean; stun: boolean; lan_discovery: boolean; ipv6: boolean; ipv6_advertise: "verified" | "always" | "never";
  powershare_auto: boolean; chunk_selection: "rarest" | "spread" | "sequential"; countries: boolean; random_ports: boolean;
  message_filter: boolean; friends_only_messages: boolean; show_shares: "nobody" | "friends" | "everybody"; protection: boolean; leecher_rules: LeecherRule[]; download_validator: boolean; nat_traversal: boolean;
  server_met_url: string; nodes_dat_url: string; api_bind: string; api_token: string; web_dir: string; proxy: string; bind_address: string;
  categories: Category[]; setup_done: boolean; profiles: Profile[]; schedule: ScheduleRule[]; keep_awake: boolean; check_updates: boolean; saved_searches: SavedSearch[]; notify: Notify;
}
export interface Notify { kind: "off" | "ntfy" | "telegram" | "webhook"; url: string; token: string; chat: string }
export interface LeecherRule { field: "nick" | "software"; pattern: string; action: "ban" | "no_upload" | "low_score" }
export interface Profile { name: string; max_upload_kbps: number; max_download_kbps: number; upload_slots: number; max_connections: number }
/** Days from 1 (Monday) to 7; none is every day. */
export interface ScheduleRule { profile: string; days: number[]; from: string; to: string }
export interface Category { name: string; incoming_dir: string }
export type EngineEvent =
  | { type: "transfers"; downloads: Download[]; uploads: Uploads }
  | { type: "log"; level: string; message: string }
  | { type: "server"; connected: boolean; name: string; high_id: boolean }
  | { type: "kad"; connected: boolean; contacts: number; firewalled: boolean }
  | { type: "search"; id: number; results: number; running: boolean }
  | { type: "search_opened"; id: number }
  | { type: "search_closed"; id: number }
  | { type: "saved_search"; id: number; text: string; new: number }
  | { type: "download_added"; hash: string; name: string }
  | { type: "download_completed"; hash: string; name: string }
  | { type: "download_removed"; hash: string }
  | { type: "library"; files: number }
  | { type: "stats"; download_rate: number; upload_rate: number }
  | { type: "message"; user: string; from: string }
  | { type: "people" };
