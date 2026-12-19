<script lang="ts">
  import { conn, del, get, post, put } from "../lib/api";
  import { copy } from "../lib/format";
  import { act, fail, toast } from "../lib/state.svelte";
  import Switch from "../lib/Switch.svelte";
  import Wizard from "../lib/Wizard.svelte";
  import { confirmIt } from "../lib/ask.svelte";
  import FolderButton from "../lib/FolderButton.svelte";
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
  const revoke = async (tok: Token) => {
    if (!(await confirmIt({ title: t("Revoke the token “{name}”?", { name: tok.name }), body: t("Apps using it lose access right away."), ok: t("Revoke") }))) return;
    await act(() => del(`/tokens/${encodeURIComponent(tok.name)}`), t("Revoked {name}", { name: tok.name }));
    loadTokens();
  };
  const unsaved = t("Nothing changes until you save.");
  const removeAt = async (list: { name: string }[], i: number, what: "category" | "profile") => {
    const name = list[i].name || t("(no name)");
    if (await confirmIt({ title: t(what === "category" ? "Remove the category “{name}”?" : "Remove the profile “{name}”?", { name }), body: unsaved, ok: t("Remove") }))
      list.splice(i, 1);
  };
  const SCOPES = { read: t("Look only"), control: t("Use (download, search…)"), admin: t("Everything") };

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

  function lines(text: string) {
    return text.split("\n").map((l) => l.trim()).filter(Boolean);
  }

  // Bandwidth presets in KB/s (0 = unlimited).
  const presets: [string, number, number][] = [
    [t("Use all my bandwidth"), 0, 0],
    [t("Keep my connection usable"), 0, 500],
    [t("Light (night mode)"), 2000, 100],
  ];

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!cfg) return;
    const body = { ...cfg, shared_dirs: lines(shared) };
    const r = await act(() => put<{ restart_required: boolean }>("/config", body));
    if (r) {
      toast(t(r.restart_required ? "Saved. Restart openmule to use the new ports or API address." : "Settings saved"));
      load();
    }
  }
</script>

<main class="content">
  <section class="pane">
    <div class="pagehead"><div><h1>{t("Settings")}</h1><p>{t("The defaults suit most people. Changes apply right away unless noted.")}</p></div></div>
    {#if cfg}
      <form class="grid" onsubmit={save}>
        <div class="panel grid">
          <h2>{t("General")}</h2>
          <div class="form">
            <label class="field"><span>{t("Your name on the network")}</span><input class="input" bind:value={cfg.nick} /></label>
            <label class="field"><span>{t("Language")}</span>
              <select class="input" value={lang} onchange={(e) => setLanguage(e.currentTarget.value)}>
                {#each languages as [code, name] (code)}<option value={code}>{name}</option>{/each}
              </select></label>
          </div>
          <Switch bind:checked={cfg.auto_connect} label={t("Connect on start")} hint={t("Log in to an eD2K server and join Kad when openmule starts.")} />
          <Switch bind:checked={cfg.check_updates} label={t("Tell me when a new version is out")} hint={t("Checks openmule's release page once a day. Nothing is installed without you.")} />
          <div class="row"><button type="button" class="btn" onclick={() => (importing = true)}>{t("Import from eMule or aMule…")}</button>
            <small>{t("Credits, servers, hashed files, shared folders and unfinished downloads.")}</small></div>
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
            <input id="conn-name" class="input" style="width:260px" placeholder={t("Name for this connection")} bind:value={connName} />
            <button type="button" class="btn" disabled={!connName.trim()} onclick={rememberThis}>{t("Remember this connection")}</button>
          </div>
        </div>

        <div class="panel grid">
          <h2>{t("Sharing and folders")}</h2>
          <label class="field"><span>{t("Shared folders (one per line)")}</span>
            <textarea class="input" rows="4" bind:value={shared} placeholder="/home/me/Shared"></textarea>
            <small>{t("Finished downloads (Incoming) are always shared. Avoid sharing your whole home folder.")}</small>
          </label>
          <div><FolderButton label={t("Add a folder…")} onpick={(p) => (shared = [...lines(shared), p].join("\n"))} /></div>
          <div class="form">
            <label class="field"><span>{t("Finished downloads (Incoming)")}</span><div class="pick"><input class="input" bind:value={cfg.incoming_dir} /><FolderButton onpick={(p) => (cfg!.incoming_dir = p)} /></div></label>
            <label class="field"><span>{t("Downloads in progress (Temp)")}</span><div class="pick"><input class="input" bind:value={cfg.temp_dir} /><FolderButton onpick={(p) => (cfg!.temp_dir = p)} /></div></label>
          </div>
          <div class="grid" style="gap:8px">
            <span style="font-weight:600">{t("Categories")}</span>
            <small class="muted">{t("Group downloads. A category can send its finished files to its own folder, which is shared too.")}</small>
            {#each cfg.categories as c, i (i)}
              <div class="row" style="gap:8px">
                <input class="input" style="flex:1" placeholder={t("Name")} aria-label={t("Category name")} bind:value={c.name} />
                <input class="input" style="flex:2" placeholder={t("Folder (empty = Incoming)")} aria-label={t("Category folder")} bind:value={c.incoming_dir} />
                <FolderButton onpick={(p) => (c.incoming_dir = p)} />
                <button type="button" class="btn ghost danger" onclick={() => removeAt(cfg!.categories, i, "category")}>{t("Remove")}</button>
              </div>
            {/each}
            <div><button type="button" class="btn" onclick={() => cfg!.categories.push({ name: "", incoming_dir: "" })}>{t("Add category")}</button></div>
          </div>
        </div>

        <div class="panel grid">
          <h2>{t("Bandwidth")}</h2>
          <div class="chips">
            {#each presets as [label, down, up] (label)}
              <button type="button" class="chip" class:on={cfg.max_download_kbps === down && cfg.max_upload_kbps === up}
                onclick={() => { cfg!.max_download_kbps = down; cfg!.max_upload_kbps = up; }}>{label}</button>
            {/each}
          </div>
          <div class="form">
            <label class="field"><span>{t("Download limit (KB/s, 0 = none)")}</span><input class="input" type="number" min="0" bind:value={cfg.max_download_kbps} /></label>
            <label class="field"><span>{t("Upload limit (KB/s, 0 = none)")}</span><input class="input" type="number" min="0" bind:value={cfg.max_upload_kbps} /></label>
            <label class="field"><span>{t("Upload slots")}</span><input class="input" type="number" min="1" bind:value={cfg.upload_slots} /></label>
            <label class="field"><span>{t("Max connections")}</span><input class="input" type="number" min="10" bind:value={cfg.max_connections} /></label>
          </div>
          <h3 style="margin:8px 0 0">{t("Profiles")}</h3>
          <small>{t("Save these limits under a name, then switch from the top bar (for example “Night” or “Gaming”).")}</small>
          {#each cfg.profiles as p, i (p.name)}
            <div class="row" style="gap:8px">
              <button type="button" class="chip" onclick={() => applyProfile(p)}>{p.name}</button>
              <small style="flex:1">↓ {p.max_download_kbps || "∞"} · ↑ {p.max_upload_kbps || "∞"} KB/s · {t("{n} slots", { n: p.upload_slots })} · {t("{n} connections", { n: p.max_connections })}</small>
              <button type="button" class="btn ghost danger" onclick={() => removeAt(cfg!.profiles, i, "profile")}>{t("Remove")}</button>
            </div>
          {/each}
          <div class="row" style="gap:8px">
            <label class="sr-only" for="profile-name">{t("Profile name")}</label>
            <input id="profile-name" class="input" style="max-width:220px" placeholder={t("Profile name")} bind:value={profileName} />
            <button type="button" class="btn" disabled={!profileName.trim()} onclick={saveProfile}>{t("Save current limits as profile")}</button>
          </div>
        </div>

        <div class="panel grid">
          <h2>{t("Connection")}</h2>
          <Switch bind:checked={cfg.upnp} label={t("Open ports on the router automatically")} hint={t("UPnP, PCP or NAT-PMP. Gives you a High ID, so more people can send you files.")} />
          <Switch bind:checked={cfg.obfuscation} label={t("Hide my traffic from simple filters")} hint={t("Protocol obfuscation, as in eMule and aMule.")} />
          <Switch bind:checked={cfg.kad} label={t("Use the Kad network")} hint={t("Serverless search and sources. Needs a restart to turn on or off.")} />
          <div class="form">
            <label class="field"><span>{t("TCP port")}</span><input class="input" type="number" min="1" max="65535" bind:value={cfg.tcp_port} /><small>{t("Needs a restart")}</small></label>
            <label class="field"><span>{t("UDP port")}</span><input class="input" type="number" min="1" max="65535" bind:value={cfg.udp_port} /><small>{t("Needs a restart")}</small></label>
            <label class="field"><span>Proxy</span><input class="input" placeholder="socks5://host:1080" bind:value={cfg.proxy} /><small>{t("Optional. socks5:// or http://, with user:pass@ if needed. Covers TCP; Kad and other UDP traffic stay direct.")}</small></label>
            <label class="field"><span>{t("Network address to use")}</span><input class="input" placeholder={t("Any")} bind:value={cfg.bind_address} /><small>{t("Optional. Your IPv4 address on one interface (a VPN, say), so all eD2K and Kad traffic goes through it. Needs a restart.")}</small></label>
          </div>
        </div>

        <details class="panel">
          <summary style="cursor:pointer;font-weight:600">{t("Advanced")}</summary>
          <div class="form" style="margin-top:14px">
            <label class="field"><span>{t("Server list URL")}</span><input class="input" bind:value={cfg.server_met_url} /></label>
            <label class="field"><span>{t("Kad bootstrap (nodes.dat) URL")}</span><input class="input" bind:value={cfg.nodes_dat_url} /></label>
            <label class="field"><span>{t("Remote access address")}</span><input class="input" bind:value={cfg.api_bind} /><small>{t("127.0.0.1 keeps it local. Other addresses require the access token. Needs a restart.")}</small></label>
            <label class="field"><span>{t("Data folder")}</span><input class="input" value={cfg.data_dir} readonly /></label>
          </div>
          <div class="grid" style="gap:8px;margin-top:14px">
            <span style="font-weight:600">{t("Access tokens")}</span>
            <small class="muted">{t("Give apps and dashboards their own token with only the rights they need. Revoke one at any time.")}</small>
            {#each tokens as tok (tok.name)}
              <div class="row" style="gap:8px"><span style="flex:1">{tok.name} <span class="muted">· {SCOPES[tok.scope]} · {tok.hint}…</span></span>
                <button type="button" class="btn ghost danger" onclick={() => revoke(tok)}>{t("Revoke")}</button></div>
            {/each}
            <div class="row" style="gap:8px">
              <input class="input" style="flex:1" placeholder={t("Name, e.g. Phone")} aria-label={t("Token name")} bind:value={tokenName} />
              <select class="input" style="width:auto" aria-label={t("Token rights")} bind:value={tokenScope}>
                {#each Object.entries(SCOPES) as [v, l] (v)}<option value={v}>{l}</option>{/each}
              </select>
              <button type="button" class="btn" disabled={!tokenName.trim()} onclick={createToken}>{t("Create")}</button>
            </div>
            {#if fresh}
              <div class="row" style="gap:8px"><small style="flex:1">{t("Token for {name} (shown once):", { name: fresh.name })} <code style="word-break:break-all">{fresh.token}</code></small>
                <button type="button" class="btn ghost" onclick={() => copy(fresh!.token).then(() => toast(t("Token copied")), fail)}>{t("Copy")}</button></div>
            {/if}
          </div>
        </details>

        <div class="row savebar">
          <button class="btn primary" type="submit" disabled={!dirty}>{t("Save changes")}</button>
          {#if dirty}<button class="btn ghost" type="button" onclick={async () => { if (await confirmIt({ title: t("Discard your changes?"), body: t("Settings go back to how they were last saved."), ok: t("Discard"), no: t("Keep editing") })) load(); }}>{t("Discard")}</button>{/if}
        </div>
      </form>
    {/if}
  </section>
</main>

{#if importing}<Wizard start={1} done={() => { importing = false; load(); }} />{/if}
