<script lang="ts">
  import { conn, del, get, post, put } from "../lib/api";
  import { copy } from "../lib/format";
  import { act, fail, toast } from "../lib/state.svelte";
  import Switch from "../lib/Switch.svelte";
  import Wizard from "../lib/Wizard.svelte";
  import { lang, languages, setLanguage, t } from "../lib/i18n";
  import type { Config } from "../lib/types";

  let cfg = $state<Config | null>(null);
  let saved = $state("");
  let shared = $state("");
  let importing = $state(false);
  // Which openmule this window controls (kept in this browser / desktop app, not the daemon).
  let connections = $state(conn.saved);
  let connName = $state("");
  const isLocal = !conn.url || conn.url === (window as { __OPENMULE_URL__?: string }).__OPENMULE_URL__;
  function rememberThis() {
    conn.remember({ name: connName.trim(), url: conn.url, token: conn.token });
    connections = conn.saved; connName = "";
  }

  async function load() {
    try {
      cfg = await get<Config>("/config");
      shared = cfg.shared_dirs.join("\n");
      saved = JSON.stringify(cfg);
    } catch (e) { fail(e); }
  }
  load();

  // Scoped API tokens: e.g. read-only for a dashboard, control for a phone app.
  type Token = { name: string; scope: "read" | "control" | "admin"; hint: string };
  let tokens = $state<Token[]>([]);
  let tokenName = $state("");
  let tokenScope = $state<Token["scope"]>("read");
  let fresh = $state<{ name: string; token: string } | null>(null);
  const loadTokens = () => get<Token[]>("/tokens").then((t) => (tokens = t), () => {});
  loadTokens();
  async function createToken() {
    const r = await act(() => post<{ name: string; token: string }>("/tokens", { name: tokenName, scope: tokenScope }));
    if (r) { fresh = r; tokenName = ""; loadTokens(); }
  }
  const revoke = (t: Token) => act(() => del(`/tokens/${encodeURIComponent(t.name)}`), `Revoked ${t.name}`).then(loadTokens);
  const SCOPES = { read: "Look only", control: "Use (download, search…)", admin: "Everything" };

  const dirty = $derived(cfg != null && (JSON.stringify({ ...cfg, shared_dirs: lines(shared) }) !== saved));

  // Connection profiles: named limits to switch between from the top bar.
  let profileName = $state("");
  function saveProfile() {
    if (!cfg || !profileName.trim()) return;
    const p = { name: profileName.trim(), max_upload_kbps: cfg.max_upload_kbps, max_download_kbps: cfg.max_download_kbps,
      upload_slots: cfg.upload_slots, max_connections: cfg.max_connections };
    cfg.profiles = [...cfg.profiles.filter((x) => x.name !== p.name), p];
    profileName = "";
  }
  const applyProfile = (p: Config["profiles"][number]) =>
    Object.assign(cfg!, { max_upload_kbps: p.max_upload_kbps, max_download_kbps: p.max_download_kbps, upload_slots: p.upload_slots, max_connections: p.max_connections });

  function lines(t: string) {
    return t.split("\n").map((l) => l.trim()).filter(Boolean);
  }

  // Bandwidth presets in KB/s (0 = unlimited).
  const presets: [string, number, number][] = [
    ["Use all my bandwidth", 0, 0],
    ["Keep my connection usable", 0, 500],
    ["Light (night mode)", 2000, 100],
  ];

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!cfg) return;
    const body = { ...cfg, shared_dirs: lines(shared) };
    const r = await act(() => put<{ restart_required: boolean }>("/config", body));
    if (r) {
      toast(r.restart_required ? "Saved. Restart openmule to use the new ports or API address." : "Settings saved");
      load();
    }
  }
</script>

<main class="content">
  <section class="pane">
    <div class="pagehead"><div><h1>Settings</h1><p>The defaults suit most people. Changes apply right away unless noted.</p></div></div>
    {#if cfg}
      <form class="grid" onsubmit={save}>
        <div class="panel grid">
          <h2>General</h2>
          <div class="form">
            <label class="field"><span>{t("Your name on the network")}</span><input class="input" bind:value={cfg.nick} /></label>
            <label class="field"><span>{t("Language")}</span>
              <select class="input" value={lang} onchange={(e) => setLanguage(e.currentTarget.value)}>
                {#each languages as [code, name] (code)}<option value={code}>{name}</option>{/each}
              </select></label>
          </div>
          <Switch bind:checked={cfg.auto_connect} label="Connect on start" hint="Log in to an eD2K server and join Kad when openmule starts." />
          <Switch bind:checked={cfg.check_updates} label="Tell me when a new version is out" hint="Checks openmule's release page once a day. Nothing is installed without you." />
          <div class="row"><button type="button" class="btn" onclick={() => (importing = true)}>{t("Import from eMule or aMule…")}</button>
            <small>Credits, servers, hashed files, shared folders and unfinished downloads.</small></div>
        </div>

        <div class="panel grid">
          <h2>{t("Connections")}</h2>
          <small>{t("Connected to {where}.", { where: isLocal ? t("this computer's openmule") : conn.url })}
            {t("Switch to another openmule, for example one on a NAS or a server.")}</small>
          <div class="chips">
            {#if !isLocal}<button type="button" class="chip" onclick={() => conn.use({ url: "", token: "" })}>{t("This computer")}</button>{/if}
            {#each connections as c (c.name)}
              <span class="row" style="gap:2px"><button type="button" class="chip" class:on={c.url === conn.url} onclick={() => conn.use(c)}>{c.name}</button>
                <button type="button" class="btn ghost" aria-label={t("Forget {name}", { name: c.name })} onclick={() => { conn.forget(c.name); connections = conn.saved; }}>×</button></span>
            {/each}
            <button type="button" class="chip" onclick={() => { sessionStorage.setItem("openmule.pick", "1"); location.reload(); }}>{t("Another openmule…")}</button>
          </div>
          <div class="row" style="gap:8px">
            <label class="sr-only" for="conn-name">{t("Name for this connection")}</label>
            <input id="conn-name" class="input" style="max-width:220px" placeholder={t("Name for this connection")} bind:value={connName} />
            <button type="button" class="btn" disabled={!connName.trim()} onclick={rememberThis}>{t("Remember this connection")}</button>
          </div>
        </div>

        <div class="panel grid">
          <h2>Sharing and folders</h2>
          <label class="field"><span>Shared folders (one per line)</span>
            <textarea class="input" rows="4" bind:value={shared} placeholder="/home/me/Shared"></textarea>
            <small>Finished downloads (Incoming) are always shared. Avoid sharing your whole home folder.</small>
          </label>
          <div class="form">
            <label class="field"><span>Finished downloads (Incoming)</span><input class="input" bind:value={cfg.incoming_dir} /></label>
            <label class="field"><span>Downloads in progress (Temp)</span><input class="input" bind:value={cfg.temp_dir} /></label>
          </div>
          <div class="grid" style="gap:8px">
            <span style="font-weight:600">Categories</span>
            <small class="muted">Group downloads. A category can send its finished files to its own folder, which is shared too.</small>
            {#each cfg.categories as c, i (i)}
              <div class="row" style="gap:8px">
                <input class="input" style="flex:1" placeholder="Name" aria-label="Category name" bind:value={c.name} />
                <input class="input" style="flex:2" placeholder="Folder (empty = Incoming)" aria-label="Category folder" bind:value={c.incoming_dir} />
                <button type="button" class="btn ghost danger" onclick={() => cfg!.categories.splice(i, 1)}>Remove</button>
              </div>
            {/each}
            <div><button type="button" class="btn" onclick={() => cfg!.categories.push({ name: "", incoming_dir: "" })}>Add category</button></div>
          </div>
        </div>

        <div class="panel grid">
          <h2>Bandwidth</h2>
          <div class="chips">
            {#each presets as [label, down, up] (label)}
              <button type="button" class="chip" class:on={cfg.max_download_kbps === down && cfg.max_upload_kbps === up}
                onclick={() => { cfg!.max_download_kbps = down; cfg!.max_upload_kbps = up; }}>{label}</button>
            {/each}
          </div>
          <div class="form">
            <label class="field"><span>Download limit (KB/s, 0 = none)</span><input class="input" type="number" min="0" bind:value={cfg.max_download_kbps} /></label>
            <label class="field"><span>Upload limit (KB/s, 0 = none)</span><input class="input" type="number" min="0" bind:value={cfg.max_upload_kbps} /></label>
            <label class="field"><span>Upload slots</span><input class="input" type="number" min="1" bind:value={cfg.upload_slots} /></label>
            <label class="field"><span>Max connections</span><input class="input" type="number" min="10" bind:value={cfg.max_connections} /></label>
          </div>
          <h3 style="margin:8px 0 0">Profiles</h3>
          <small>Save these limits under a name, then switch from the top bar (for example “Night” or “Gaming”).</small>
          {#each cfg.profiles as p, i (p.name)}
            <div class="row" style="gap:8px">
              <button type="button" class="chip" onclick={() => applyProfile(p)}>{p.name}</button>
              <small style="flex:1">↓ {p.max_download_kbps || "∞"} · ↑ {p.max_upload_kbps || "∞"} KB/s · {p.upload_slots} slots · {p.max_connections} connections</small>
              <button type="button" class="btn ghost danger" onclick={() => cfg!.profiles.splice(i, 1)}>Remove</button>
            </div>
          {/each}
          <div class="row" style="gap:8px">
            <label class="sr-only" for="profile-name">Profile name</label>
            <input id="profile-name" class="input" style="max-width:220px" placeholder="Profile name" bind:value={profileName} />
            <button type="button" class="btn" disabled={!profileName.trim()} onclick={saveProfile}>Save current limits as profile</button>
          </div>
        </div>

        <div class="panel grid">
          <h2>Connection</h2>
          <Switch bind:checked={cfg.upnp} label="Open ports on the router automatically" hint="UPnP. Gives you a High ID, so more people can send you files." />
          <Switch bind:checked={cfg.obfuscation} label="Hide my traffic from simple filters" hint="Protocol obfuscation, as in eMule and aMule." />
          <Switch bind:checked={cfg.kad} label="Use the Kad network" hint="Serverless search and sources. Needs a restart to turn on or off." />
          <div class="form">
            <label class="field"><span>TCP port</span><input class="input" type="number" min="1" max="65535" bind:value={cfg.tcp_port} /><small>Needs a restart</small></label>
            <label class="field"><span>UDP port</span><input class="input" type="number" min="1" max="65535" bind:value={cfg.udp_port} /><small>Needs a restart</small></label>
            <label class="field"><span>Proxy</span><input class="input" placeholder="socks5://host:1080" bind:value={cfg.proxy} /><small>Optional. socks5:// or http://, with user:pass@ if needed. Covers TCP; Kad and other UDP traffic stay direct.</small></label>
            <label class="field"><span>Network address to use</span><input class="input" placeholder="Any" bind:value={cfg.bind_address} /><small>Optional. Your IPv4 address on one interface (a VPN, say), so all eD2K and Kad traffic goes through it. Needs a restart.</small></label>
          </div>
        </div>

        <details class="panel">
          <summary style="cursor:pointer;font-weight:600">Advanced</summary>
          <div class="form" style="margin-top:14px">
            <label class="field"><span>Server list URL</span><input class="input" bind:value={cfg.server_met_url} /></label>
            <label class="field"><span>Kad bootstrap (nodes.dat) URL</span><input class="input" bind:value={cfg.nodes_dat_url} /></label>
            <label class="field"><span>Remote access address</span><input class="input" bind:value={cfg.api_bind} /><small>127.0.0.1 keeps it local. Other addresses require the access token. Needs a restart.</small></label>
            <label class="field"><span>Data folder</span><input class="input" value={cfg.data_dir} readonly /></label>
          </div>
          <div class="grid" style="gap:8px;margin-top:14px">
            <span style="font-weight:600">Access tokens</span>
            <small class="muted">Give apps and dashboards their own token with only the rights they need. Revoke one at any time.</small>
            {#each tokens as t (t.name)}
              <div class="row" style="gap:8px"><span style="flex:1">{t.name} <span class="muted">· {SCOPES[t.scope]} · {t.hint}…</span></span>
                <button type="button" class="btn ghost danger" onclick={() => revoke(t)}>Revoke</button></div>
            {/each}
            <div class="row" style="gap:8px">
              <input class="input" style="flex:1" placeholder="Name, e.g. Phone" aria-label="Token name" bind:value={tokenName} />
              <select class="input" style="width:auto" aria-label="Token rights" bind:value={tokenScope}>
                {#each Object.entries(SCOPES) as [v, l] (v)}<option value={v}>{l}</option>{/each}
              </select>
              <button type="button" class="btn" disabled={!tokenName.trim()} onclick={createToken}>Create</button>
            </div>
            {#if fresh}
              <div class="row" style="gap:8px"><small style="flex:1">Token for <b>{fresh.name}</b> (shown once): <code style="word-break:break-all">{fresh.token}</code></small>
                <button type="button" class="btn ghost" onclick={() => copy(fresh!.token).then(() => toast("Token copied"), fail)}>Copy</button></div>
            {/if}
          </div>
        </details>

        <div class="row" style="position:sticky;bottom:0;padding:8px 0;background:var(--bg)">
          <button class="btn primary" type="submit" disabled={!dirty}>Save changes</button>
          {#if dirty}<button class="btn ghost" type="button" onclick={load}>Discard</button>{/if}
        </div>
      </form>
    {/if}
  </section>
</main>

{#if importing}<Wizard start={1} done={() => { importing = false; load(); }} />{/if}
