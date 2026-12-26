<script lang="ts">
  import { conn, del, get, mediaUrl, post, put } from "../lib/api";
  import { copy } from "../lib/format";
  import { act, app, fail, toast } from "../lib/state.svelte";
  import Switch from "../lib/Switch.svelte";
  import Wizard from "../lib/Wizard.svelte";
  import { confirmIt } from "../lib/ask.svelte";
  import FolderButton from "../lib/FolderButton.svelte";
  import { atSignIn, local, restart as restartApp } from "../lib/desktop";
  import Icon from "../lib/Icon.svelte";
  import { lang, languages, setLanguage, t } from "../lib/i18n";
  import type { Config, ScheduleRule } from "../lib/types";

  let cfg = $state<Config | null>(null);
  // Requiring obfuscation means using it (the engine does the same).
  $effect(() => { if (cfg?.require_obfuscation && !cfg.obfuscation) cfg.obfuscation = true; });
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
  // Only in the desktop app; changed at once, as it is the system's setting and not openmule's.
  let signIn = $state(false);
  let signInNow = false;
  if (local) atSignIn.get().then((on) => (signIn = signInNow = on), () => {});
  $effect(() => {
    if (signIn === signInNow) return;
    signInNow = signIn;
    atSignIn.set(signIn).catch((e) => { signIn = signInNow = !signInNow; fail(e); });
  });

  function backup() {
    const a = document.createElement("a");
    a.href = mediaUrl("/backup");
    a.click();
  }
  async function restore(e: Event & { currentTarget: HTMLInputElement }) {
    const picker = e.currentTarget;
    const file = picker.files?.[0];
    if (!file) return;
    const yes = await confirmIt({ title: t("Restore this backup?"), ok: t("Restore"),
      body: t("Your identity, credits, statistics and settings here are replaced when openmule starts again. Downloads stay as they are, and what is replaced is kept in the data folder.") });
    if (yes && (await act(() => post("/restore", file)))) {
      if (local && (await confirmIt({ title: t("Restart openmule now?"), danger: false, ok: t("Restart"), no: t("Later"), body: t("The backup is put in place when openmule starts again.") })))
        await act(restartApp);
      else toast(t("Restart openmule to finish restoring."));
    }
    picker.value = "";
  }

  // Monday to Sunday in the user's language (5 January 1970 was a Monday).
  const DAYS = [1, 2, 3, 4, 5, 6, 7].map((n) => [n, new Date((n + 3) * 864e5)] as const)
    .map(([n, d]) => ({ n, short: d.toLocaleDateString(lang, { weekday: "short", timeZone: "UTC" }), long: d.toLocaleDateString(lang, { weekday: "long", timeZone: "UTC" }) }));
  const toggleDay = (r: ScheduleRule, n: number) => {
    // No days means every day: taking one out leaves the other six.
    const days = r.days.length ? r.days : DAYS.map((d) => d.n);
    const next = days.includes(n) ? days.filter((d) => d !== n) : [...days, n].sort();
    if (next.length) r.days = next.length === 7 ? [] : next;
  };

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

  // Sections, like the system's settings app: one at a time, found by name or by any setting in them.
  type Sec = "general" | "connections" | "folders" | "speed" | "network" | "protection" | "remote" | "advanced";
  const SECTIONS: { id: Sec; icon: string; label: string; keys: string[] }[] = [
    { id: "general", icon: "settings", label: "General", keys: ["Your name on the network", "Language", "Connect on start", "Tell me when a new version is out", "Show where people are from", "Import from eMule or aMule…", "Version", ...(local ? ["Open openmule when I sign in", "Keep the computer awake while files are moving"] : []), "Backup", "Messages to your phone", "Telegram", "ntfy", "Webhook"] },
    { id: "connections", icon: "swap", label: "Connections", keys: ["This computer", "Another openmule…", "Remember this connection"] },
    { id: "folders", icon: "folder", label: "Sharing and folders", keys: ["Shared folders", "Finished downloads (Incoming)", "Downloads in progress (Temp)", "Categories", "Serve rare files first", "Which parts to download first"] },
    { id: "speed", icon: "gauge", label: "Bandwidth", keys: ["Download limit (KB/s, 0 = none)", "Upload limit (KB/s, 0 = none)", "Upload slots", "Max connections", "Profiles", "Schedule"] },
    { id: "network", icon: "plug", label: "Network and ports", keys: ["Connection", "Open ports on the router automatically", "Hide my traffic from simple filters", "Only talk to clients that hide their traffic", "Use the Kad network", "Use IPv6", "Share my IPv6 address", "Find openmule on my local network", "TCP port", "UDP port", "New random ports at every start", "Proxy", "Network address to use"] },
    { id: "protection", icon: "shield", label: "Protection", keys: ["Protect me from leechers", "Rules", "Filter spam messages", "Ask before downloading a file again"] },
    { id: "remote", icon: "key", label: "Remote access", keys: ["Remote access address", "Access tokens"] },
    { id: "advanced", icon: "sliders", label: "Advanced", keys: ["Server list URL", "Kad bootstrap (nodes.dat) URL", "Data folder"] },
  ];
  const fromHash = new URLSearchParams(location.hash.split("?")[1] ?? "").get("s") as Sec | null;
  let section = $state<Sec>(SECTIONS.some((x) => x.id === fromHash) ? fromHash! : "general");
  $effect(() => history.replaceState(null, "", `#/settings?s=${section}`));
  let query = $state("");
  const found = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    return SECTIONS.filter((x) => words.every((w) => [x.label, ...x.keys, x.id].some((k) => t(k).toLowerCase().includes(w) || k.toLowerCase().includes(w))));
  });
  const current = $derived(SECTIONS.find((x) => x.id === section)!);
  const profileNow = $derived(cfg?.profiles.find((p) => p.max_download_kbps === cfg!.max_download_kbps && p.max_upload_kbps === cfg!.max_upload_kbps
    && p.upload_slots === cfg!.upload_slots && p.max_connections === cfg!.max_connections)?.name);
  function summary(id: Sec): string {
    if (!cfg) return "";
    switch (id) {
      case "general": return `${cfg.nick} · ${languages.find(([c]) => c === lang)?.[1] ?? lang}`;
      case "connections": return isLocal ? t("This computer") : conn.url.replace(/^https?:\/\//, "");
      case "folders": return t("{n} folders · {m} categories", { n: lines(shared).length, m: cfg.categories.length });
      case "speed": return profileNow ? t("Profile: {name}", { name: profileNow }) : `↓ ${cfg.max_download_kbps || "∞"} · ↑ ${cfg.max_upload_kbps || "∞"} KB/s`;
      case "network": return `TCP ${cfg.tcp_port} · UDP ${cfg.udp_port}${cfg.kad ? " · Kad" : ""}`;
      case "protection": return cfg.protection ? t("{n} rules", { n: cfg.leecher_rules.length }) : t("Off");
      case "remote": return tokens.length === 1 ? t("1 token") : t("{n} tokens", { n: tokens.length });
      case "advanced": return t("Only if you know what it does");
    }
  }

  let newFolder = $state("");
  const addFolder = (p: string) => { if (p.trim()) shared = [...lines(shared), p.trim()].join("\n"); newFolder = ""; };
  async function unshare(dir: string) {
    if (await confirmIt({ title: t("Stop sharing “{name}”?", { name: dir }), body: t("The files stay on your disk. Nothing changes until you save."), ok: t("Stop sharing") }))
      shared = lines(shared).filter((d) => d !== dir).join("\n");
  }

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

{#snippet restart()}<span class="restart" title={t("Needs a restart")}>↻</span>{/snippet}

<main class="content settings">
  <aside class="sections" aria-label={t("Settings sections")}>
    <h1>{t("Settings")}</h1>
    <label class="filter sec-search">
      <Icon name="search" /><span class="sr-only">{t("Find a setting")}</span>
      <input bind:value={query} placeholder={t("Find a setting")} autocomplete="off"
        onkeydown={(e) => { if (e.key === "Enter" && found[0]) section = found[0].id; }} />
    </label>
    <nav class="sec-list">
      {#each found as x (x.id)}
        <button class="sec" aria-current={section === x.id ? "page" : undefined} onclick={() => (section = x.id)}>
          <span class="tile"><Icon name={x.icon} /></span>
          <span class="txt"><b>{t(x.label)}</b><small>{summary(x.id)}</small></span>
        </button>
      {:else}
        <p class="muted" style="padding:6px 10px;font-size:13px">{t("No setting matches.")}</p>
      {/each}
    </nav>
    <p class="sec-note">{t("Changes are kept when you save them. Those marked")} <span class="restart">↻</span> {t("need a restart.")}</p>
  </aside>

  <section class="pane sec-pane">
    {#if cfg}
      <form id="settings-form" class="sec-body" onsubmit={save}>
        <select class="input sec-select" aria-label={t("Settings sections")} bind:value={section}>
          {#each SECTIONS as x (x.id)}<option value={x.id}>{t(x.label)}</option>{/each}
        </select>
        <div class="sec-head"><h1>{t(current.label)}</h1></div>

        {#if section === "general"}
          <div class="group">
            <label class="srow"><span class="lab">{t("Your name on the network")}</span><input class="input" bind:value={cfg.nick} /></label>
            <label class="srow"><span class="lab">{t("Language")}</span>
              <select class="input" value={lang} onchange={(e) => setLanguage(e.currentTarget.value)}>
                {#each languages as [code, name] (code)}<option value={code}>{name}</option>{/each}
              </select></label>
          </div>
          <div class="group-title">{t("When openmule starts")}</div>
          <div class="group">
            {#if local}<div class="srow"><Switch bind:checked={signIn} label={t("Open openmule when I sign in")} hint={t("It starts in the tray, without a window.")} /></div>{/if}
            <div class="srow"><Switch bind:checked={cfg.auto_connect} label={t("Connect on start")} hint={t("Log in to an eD2K server and join Kad when openmule starts.")} /></div>
            <div class="srow"><Switch bind:checked={cfg.check_updates} label={t("Tell me when a new version is out")} hint={t("Checks openmule's release page once a day. Nothing is installed without you.")} /></div>
            <div class="srow"><Switch bind:checked={cfg.countries} label={t("Show where people are from")} hint={t("A flag next to each source and upload. Downloads a free country list from DB-IP once a month.")} restart /></div>
          </div>
          {#if local}
            <div class="group-title">{t("While it runs")}</div>
            <div class="group">
              <div class="srow"><Switch bind:checked={cfg.keep_awake} label={t("Keep the computer awake while files are moving")} hint={t("The screen can still turn off, and the computer sleeps as usual once nothing moves.")} /></div>
            </div>
          {/if}
          <div class="group-title">{t("Messages to your phone")}</div>
          <div class="group">
            <label class="srow"><span class="lab">{t("Send them with")}<small>{t("When a download finishes, a saved search finds something or the disk is almost full.")}</small></span>
              <select class="input" bind:value={cfg.notify.kind}>
                <option value="off">{t("Nothing (off)")}</option>
                <option value="ntfy">ntfy</option>
                <option value="telegram">Telegram</option>
                <option value="webhook">Webhook (Discord, Slack…)</option>
              </select></label>
            {#if cfg.notify.kind === "telegram"}
              <label class="srow"><span class="lab">{t("Bot token")}<small>{t("Create a bot with @BotFather, then write to it once so it may answer you.")}</small></span><input class="input" autocomplete="off" placeholder="123456:ABC…" bind:value={cfg.notify.token} /></label>
              <label class="srow"><span class="lab">{t("Chat ID")}<small>{t("Yours is the number @userinfobot tells you.")}</small></span><input class="input" autocomplete="off" bind:value={cfg.notify.chat} /></label>
            {:else if cfg.notify.kind !== "off"}
              <label class="srow"><span class="lab">{t(cfg.notify.kind === "ntfy" ? "Topic address" : "Address")}{#if cfg.notify.kind === "ntfy"}<small>{t("Choose a name nobody would guess and subscribe to it in the ntfy app.")}</small>{/if}</span>
                <input class="input" type="url" placeholder={cfg.notify.kind === "ntfy" ? "https://ntfy.sh/…" : "https://…"} bind:value={cfg.notify.url} /></label>
              {#if cfg.notify.kind === "ntfy"}<label class="srow"><span class="lab">{t("Access token (optional)")}</span><input class="input" autocomplete="off" bind:value={cfg.notify.token} /></label>{/if}
            {/if}
            {#if cfg.notify.kind !== "off"}
              <div class="srow foot"><button type="button" class="btn" onclick={() => act(() => post("/notify", cfg!.notify), t("Sent. Look at your phone."))}>{t("Send a test")}</button></div>
            {/if}
          </div>
          <div class="group-title">{t("Coming from eMule or aMule?")}</div>
          <div class="group">
            <div class="srow"><span class="lab grow">{t("Import from eMule or aMule…")}<small>{t("Credits, servers, hashed files, shared folders and unfinished downloads.")}</small></span>
              <button type="button" class="btn" onclick={() => (importing = true)}>{t("Import…")}</button></div>
          </div>
          <div class="group-title">{t("Backup")}</div>
          <div class="group">
            <div class="srow"><span class="lab grow">{t("Save a backup")}<small>{t("Your identity, credits, servers, statistics and settings, without the downloads. Keep it safe: whoever has it can pass for you and read your tokens.")}</small></span>
              <button type="button" class="btn" onclick={backup}>{t("Save…")}</button></div>
            <div class="srow"><span class="lab grow">{t("Restore a backup")}<small>{t("On this computer or a new one. Don't use the same identity on two computers at once.")}</small></span>
              <label class="btn">{t("Choose…")}<input class="sr-only" type="file" accept=".zip,application/zip" onchange={restore} /></label></div>
          </div>
          <div class="group-title">openmule</div>
          <div class="group">
            <div class="srow"><span class="lab grow">{t("Version")}</span>
              <span>{app.status?.version}</span></div>
          </div>

        {:else if section === "connections"}
          <p class="sec-desc">{t("Connected to {where}.", { where: isLocal ? t("this computer's openmule") : conn.url })} {t("Switch to another openmule, for example one on a NAS or a server.")}</p>
          <div class="group">
            {#if !isLocal}
              <div class="srow"><span class="lab grow">{t("This computer")}</span><button type="button" class="btn" onclick={() => conn.use({ url: "", token: "" })}>{t("Connect")}</button></div>
            {/if}
            {#each connections as c (c.name)}
              <div class="srow"><span class="lab grow">{c.name}<small>{c.url}</small></span>
                {#if c.url === conn.url}<span class="status dl">{t("Connected")}</span>{:else}<button type="button" class="btn" onclick={() => conn.use(c)}>{t("Connect")}</button>{/if}
                <button type="button" class="icon-btn small" aria-label={t("Forget {name}", { name: c.name })}
                  onclick={async () => { if (await confirmIt({ title: t("Forget “{name}”?", { name: c.name }), body: t("You can add it again with its address and token."), ok: t("Forget") })) { conn.forget(c.name); connections = conn.saved; } }}><Icon name="close" /></button></div>
            {/each}
            <div class="srow foot"><button type="button" class="btn" onclick={() => { sessionStorage.setItem("openmule.pick", "1"); location.reload(); }}>{t("Another openmule…")}</button></div>
          </div>
          {#if !isLocal}
            <div class="group-title">{t("Remember this connection")}</div>
            <div class="group">
              <div class="srow">
                <label class="sr-only" for="conn-name">{t("Name for this connection")}</label>
                <input id="conn-name" class="input" style="flex:1" placeholder={t("Name for this connection")} bind:value={connName} />
                <button type="button" class="btn" disabled={!connName.trim()} onclick={rememberThis}>{t("Remember")}</button>
              </div>
            </div>
          {/if}

        {:else if section === "folders"}
          <p class="sec-desc">{t("What you share with the network and where your downloads go.")}</p>
          <div class="group-title">{t("Shared folders")}</div>
          <div class="group">
            {#each lines(shared) as dir (dir)}
              <div class="srow"><span class="fic"><Icon name="folder" /></span><span class="lab grow mono-path" title={dir}>{dir}</span>
                <button type="button" class="icon-btn small" aria-label={t("Stop sharing {name}", { name: dir })} onclick={() => unshare(dir)}><Icon name="close" /></button></div>
            {/each}
            <div class="srow"><span class="fic muted"><Icon name="folder" /></span><span class="lab grow mono-path" title={cfg.incoming_dir}>{cfg.incoming_dir}<small>{t("Finished downloads, always shared")}</small></span></div>
            <div class="srow foot">
              <label class="sr-only" for="new-folder">{t("Folder to share")}</label>
              <input id="new-folder" class="input" style="flex:1" placeholder={t("Folder to share, e.g. /home/me/Shared")} bind:value={newFolder}
                onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); addFolder(newFolder); } }} />
              <button type="button" class="btn" disabled={!newFolder.trim()} onclick={() => addFolder(newFolder)}>{t("Add")}</button>
              <FolderButton label={t("Choose…")} onpick={addFolder} />
            </div>
          </div>
          <p class="sec-hint">{t("Avoid sharing your whole home folder.")}</p>
          <div class="group-title">{t("Where downloads are saved")}</div>
          <div class="group">
            <label class="srow"><span class="lab">{t("Finished")}</span><span class="pick"><input class="input" bind:value={cfg.incoming_dir} /><FolderButton onpick={(p) => (cfg!.incoming_dir = p)} /></span></label>
            <label class="srow"><span class="lab">{t("In progress (temporary)")}<small>{t("Best on a fast disk")}</small></span><span class="pick"><input class="input" bind:value={cfg.temp_dir} /><FolderButton onpick={(p) => (cfg!.temp_dir = p)} /></span></label>
          </div>
          <div class="group-title">{t("Categories")}</div>
          <div class="group">
            {#each cfg.categories as c, i (i)}
              <div class="srow">
                <input class="input cat-name" placeholder={t("Name")} aria-label={t("Category name")} bind:value={c.name} />
                <span class="pick"><input class="input" placeholder={t("Same as finished downloads")} aria-label={t("Category folder")} bind:value={c.incoming_dir} /><FolderButton onpick={(p) => (c.incoming_dir = p)} /></span>
                <button type="button" class="icon-btn small" aria-label={t("Remove the category “{name}”?", { name: c.name })} onclick={() => removeAt(cfg!.categories, i, "category")}><Icon name="close" /></button>
              </div>
            {/each}
            <div class="srow foot"><button type="button" class="btn" onclick={() => cfg!.categories.push({ name: "", incoming_dir: "" })}>{t("Add category")}</button>
              <small>{t("Group downloads. A category can send its finished files to its own folder, which is shared too.")}</small></div>
          </div>
          <div class="group-title">{t("Sharing")}</div>
          <div class="group">
            <div class="srow"><Switch bind:checked={cfg.powershare_auto} label={t("Serve rare files first")} hint={t("People asking for files few others have get a slot before the queue (PowerShare). Files set to Release always do. Half the slots stay for everyone else.")} /></div>
            <label class="srow"><span class="lab">{t("Which parts to download first")}</span>
              <select class="input" bind:value={cfg.chunk_selection}>
                <option value="rarest">{t("Finish started parts, then the rarest")}</option>
                <option value="spread">{t("Always the rarest (helps spread a file)")}</option>
                <option value="sequential">{t("In order (to watch while downloading)")}</option>
              </select></label>
          </div>

        {:else if section === "speed"}
          <div class="group-title">{t("How do you want to use your connection?")}</div>
          <div class="chips">
            {#each presets as [label, down, up] (label)}
              <button type="button" class="chip" class:on={cfg.max_download_kbps === down && cfg.max_upload_kbps === up}
                onclick={() => { cfg!.max_download_kbps = down; cfg!.max_upload_kbps = up; }}>{label}</button>
            {/each}
          </div>
          <div class="group-title">{t("Limits")}</div>
          <div class="group">
            <label class="srow"><span class="lab">{t("Download limit")}<small>{t("KB/s, 0 = none")}</small></span><input class="input num-in" type="number" min="0" bind:value={cfg.max_download_kbps} /></label>
            <label class="srow"><span class="lab">{t("Upload limit")}<small>{t("KB/s, 0 = none")}</small></span><input class="input num-in" type="number" min="0" bind:value={cfg.max_upload_kbps} /></label>
            <div class="srow"><Switch bind:checked={cfg.speed_sense} label={t("Slow uploads down when the connection gets slow")} hint={t("Measures your connection's response time while uploading, like eMule's Upload SpeedSense, and never goes over the upload limit. It sends small pings to public servers of Cloudflare and Google.")} /></div>
            <label class="srow"><span class="lab">{t("Upload slots")}</span><input class="input num-in" type="number" min="1" bind:value={cfg.upload_slots} /></label>
            <label class="srow"><span class="lab">{t("Max connections")}</span><input class="input num-in" type="number" min="10" bind:value={cfg.max_connections} /></label>
          </div>
          <div class="group-title">{t("Profiles")}</div>
          <div class="group">
            {#each cfg.profiles as p, i (p.name)}
              <div class="srow">
                <span class="lab grow">{p.name}<small>↓ {p.max_download_kbps || "∞"} · ↑ {p.max_upload_kbps || "∞"} KB/s · {t("{n} slots", { n: p.upload_slots })} · {t("{n} connections", { n: p.max_connections })}</small></span>
                <button type="button" class="btn" onclick={() => applyProfile(p)}>{t("Use")}</button>
                <button type="button" class="icon-btn small" aria-label={t("Remove the profile “{name}”?", { name: p.name })} onclick={() => removeAt(cfg!.profiles, i, "profile")}><Icon name="close" /></button>
              </div>
            {/each}
            <div class="srow foot">
              <label class="sr-only" for="profile-name">{t("Profile name")}</label>
              <input id="profile-name" class="input" style="flex:1;max-width:240px" placeholder={t("Profile name")} bind:value={profileName} />
              <button type="button" class="btn" disabled={!profileName.trim()} onclick={saveProfile}>{t("Save current limits as profile")}</button>
            </div>
          </div>
          <p class="sec-hint">{t("Save these limits under a name, then switch from the top bar (for example “Night” or “Gaming”).")}</p>
          <div class="group-title">{t("Schedule")}</div>
          <div class="group">
            {#each cfg.schedule as r, i (i)}
              <div class="srow rule">
                <select class="input" aria-label={t("Profile")} bind:value={r.profile}>
                  {#each cfg.profiles as p (p.name)}<option value={p.name}>{p.name}</option>{/each}
                </select>
                <input class="input" type="time" required aria-label={t("From")} bind:value={r.from} />
                <span class="muted">–</span>
                <input class="input" type="time" required aria-label={t("Until")} bind:value={r.to} />
                <span class="days">
                  {#each DAYS as d (d.n)}
                    {@const on = !r.days.length || r.days.includes(d.n)}
                    <button type="button" class="chip" class:on aria-pressed={on} aria-label={d.long} onclick={() => toggleDay(r, d.n)}>{d.short}</button>
                  {/each}
                </span>
                <button type="button" class="icon-btn small" aria-label={t("Remove rule")} onclick={() => cfg!.schedule.splice(i, 1)}><Icon name="close" /></button>
              </div>
            {/each}
            <div class="srow foot"><button type="button" class="btn" disabled={!cfg.profiles.length}
                onclick={() => cfg!.schedule.push({ profile: cfg!.profiles[0].name, days: [], from: "23:00", to: "08:00" })}>{t("Add a time")}</button>
              <small>{cfg.profiles.length ? t("Uses a profile at those hours and the limits above the rest of the time. If two overlap, the first one counts.") : t("Save a profile first: the schedule switches between them.")}</small></div>
          </div>
          <p class="sec-hint">{t("openmule's clock says {time}.", { time: app.status?.clock ?? "–" })}
            {#if app.status?.scheduled}{t("The schedule is using “{name}” now.", { name: app.status.scheduled })}{/if}</p>

        {:else if section === "network"}
          <div class="group">
            <div class="srow"><Switch bind:checked={cfg.upnp} label={t("Open ports on the router automatically")} hint={t("UPnP, PCP or NAT-PMP. Gives you a High ID, so more people can send you files.")} /></div>
            <div class="srow"><Switch bind:checked={cfg.stun} label={t("Get through my provider's shared address")} hint={t("With a Low ID behind CGNAT, asks a public STUN server for a port of our own; the server sees your IP address. Not every provider allows it. Off while a proxy is set.")} /></div>
            <div class="srow"><Switch bind:checked={cfg.obfuscation} label={t("Hide my traffic from simple filters")} hint={t("Protocol obfuscation, as in eMule and aMule.")} /></div>
            <div class="srow"><Switch bind:checked={cfg.require_obfuscation} label={t("Only talk to clients that hide their traffic")} hint={t("Refuses unobfuscated connections. Fewer sources, but nothing travels in the clear.")} /></div>
            <div class="srow"><Switch bind:checked={cfg.kad} label={t("Use the Kad network")} hint={t("Serverless search and sources.")} restart /></div>
            {#if cfg.kad}
              <div class="srow"><Switch bind:checked={cfg.nat_traversal} label={t("Connect Low IDs to each other")} hint={t("When both sides have a Low ID, the server helps them reach each other over UDP (NAT traversal).")} restart /></div>
            {/if}
            <div class="srow"><Switch bind:checked={cfg.ipv6} label={t("Use IPv6")} hint={t("Reaches more people, even when your IPv4 has a Low ID. Off while a proxy or a network address is set.")} restart /></div>
            {#if cfg.ipv6}
              <label class="srow"><span class="lab">{t("Share my IPv6 address")}<small>{t("Others connect to the address they are told, so share it only when it is reachable.")}</small></span>
                <select class="input" bind:value={cfg.ipv6_advertise}>
                  <option value="verified">{t("Once a server has tested it")}</option>
                  <option value="always">{t("Always (the TCP port is open for IPv6)")}</option>
                  <option value="never">{t("Never")}</option>
                </select></label>
            {/if}
            <div class="srow"><Switch bind:checked={cfg.lan_discovery} label={t("Find openmule on my local network")} hint={t("Downloads from other computers at home or in the office at full speed, without using your internet connection. They see that you run openmule, not what you share.")} restart /></div>
          </div>
          <div class="group-title">{t("Ports")}</div>
          <div class="group">
            <label class="srow"><span class="lab">{t("TCP port")} {@render restart()}</span><input class="input num-in" type="number" min="1" max="65535" bind:value={cfg.tcp_port} /></label>
            <label class="srow"><span class="lab">{t("UDP port")} {@render restart()}</span><input class="input num-in" type="number" min="1" max="65535" bind:value={cfg.udp_port} /></label>
            <div class="srow"><Switch bind:checked={cfg.random_ports} label={t("New random ports at every start")} hint={t("Harder to block by port. Needs the router to open ports automatically.")} restart /></div>
            {#if app.status && (app.status.tcp_port !== cfg.tcp_port || app.status.udp_port !== cfg.udp_port)}
              <div class="srow"><span class="lab">{t("Ports in use now")}<small>TCP {app.status.tcp_port}, UDP {app.status.udp_port}</small></span></div>
            {/if}
          </div>
          <div class="group-title">{t("Optional")}</div>
          <div class="group">
            <label class="srow"><span class="lab">Proxy<small>{t("socks5:// or http://, with user:pass@ if needed. Covers TCP; Kad and other UDP traffic stay direct.")}</small></span><input class="input" placeholder="socks5://host:1080" bind:value={cfg.proxy} /></label>
            <label class="srow"><span class="lab">{t("Network address to use")} {@render restart()}<small>{t("Your IPv4 address on one interface (a VPN, say), so all eD2K and Kad traffic goes through it. If that address disappears, openmule stops all traffic until it is back.")}</small></span><input class="input" placeholder={t("Any")} bind:value={cfg.bind_address} /></label>
          </div>

        {:else if section === "protection"}
          <div class="group">
            <div class="srow"><Switch bind:checked={cfg.protection} label={t("Protect me from leechers")} hint={t("Bans clients that change their user hash or ask for a slot again and again, and applies your rules below.")} /></div>
            <div class="srow"><Switch bind:checked={cfg.message_filter} label={t("Filter spam messages")} hint={t("Drops chat messages with web links from strangers, and floods.")} /></div>
            <div class="srow"><Switch bind:checked={cfg.friends_only_messages} label={t("Messages from friends only")} /></div>
            <label class="srow"><span class="lab">{t("Who can see the list of your shared files")}<small>{t("Others can always find each file by searching; this is about the whole list.")}</small></span>
              <select class="input" style="flex:none;width:auto" bind:value={cfg.show_shares}>
                <option value="nobody">{t("Nobody")}</option>
                <option value="friends">{t("Friends")}</option>
                <option value="everybody">{t("Everybody")}</option>
              </select></label>
            <div class="srow"><Switch bind:checked={cfg.download_validator} label={t("Ask before downloading a file again")} hint={t("When you finished or cancelled the same file before.")} /></div>
          </div>
          {#if cfg.protection}
            <div class="group-title">{t("Rules")}</div>
            <div class="group">
              {#each cfg.leecher_rules as r, i (i)}
                <div class="srow">
                  <select class="input" style="width:auto" aria-label={t("Looks at")} bind:value={r.field}>
                    <option value="nick">{t("Name")}</option>
                    <option value="software">{t("Client software")}</option>
                  </select>
                  <input class="input" style="flex:1" placeholder={t("Text it contains")} aria-label={t("Text it contains")} bind:value={r.pattern} />
                  <select class="input" style="width:auto" aria-label={t("Then")} bind:value={r.action}>
                    <option value="ban">{t("Ban")}</option>
                    <option value="no_upload">{t("Never upload to it")}</option>
                    <option value="low_score">{t("Upload to it last")}</option>
                  </select>
                  <button type="button" class="icon-btn small" aria-label={t("Remove rule")} onclick={() => cfg!.leecher_rules.splice(i, 1)}><Icon name="close" /></button>
                </div>
              {/each}
              <div class="srow foot"><button type="button" class="btn" onclick={() => cfg!.leecher_rules.push({ field: "software", pattern: "", action: "ban" })}>{t("Add rule")}</button>
                <small>{t("Matches anywhere in the name or software, ignoring case. Computers on your local network are never punished.")}</small></div>
            </div>
          {/if}

        {:else if section === "remote"}
          <p class="sec-desc">{t("Control this openmule from a browser, a phone or another computer.")}</p>
          <div class="group">
            <label class="srow"><span class="lab">{t("Remote access address")} {@render restart()}<small>{t("127.0.0.1 keeps it local. Other addresses require the access token.")}</small></span><input class="input" bind:value={cfg.api_bind} /></label>
          </div>
          <div class="group-title">{t("Access tokens")}</div>
          <div class="group">
            {#each tokens as tok (tok.name)}
              <div class="srow"><span class="lab grow">{tok.name}<small>{SCOPES[tok.scope]} · {tok.hint}…</small></span>
                <button type="button" class="btn ghost danger" onclick={() => revoke(tok)}>{t("Revoke")}</button></div>
            {/each}
            <div class="srow foot">
              <input class="input" style="flex:1" placeholder={t("Name, e.g. Phone")} aria-label={t("Token name")} bind:value={tokenName} />
              <select class="input" style="width:auto" aria-label={t("Token rights")} bind:value={tokenScope}>
                {#each Object.entries(SCOPES) as [v, l] (v)}<option value={v}>{l}</option>{/each}
              </select>
              <button type="button" class="btn" disabled={!tokenName.trim()} onclick={createToken}>{t("Create")}</button>
            </div>
          </div>
          {#if fresh}
            <div class="group" style="margin-top:10px">
              <div class="srow"><span class="lab grow">{t("Token for {name} (shown once):", { name: fresh.name })}<small><code style="word-break:break-all">{fresh.token}</code></small></span>
                <button type="button" class="btn" onclick={() => copy(fresh!.token).then(() => toast(t("Token copied")), fail)}>{t("Copy")}</button></div>
            </div>
          {/if}
          <p class="sec-hint">{t("Give apps and dashboards their own token with only the rights they need. Revoke one at any time.")}</p>

        {:else}
          <p class="sec-desc">{t("The defaults suit most people.")}</p>
          <div class="group">
            <label class="srow"><span class="lab">{t("Server list URL")}</span><input class="input" bind:value={cfg.server_met_url} /></label>
            <label class="srow"><span class="lab">{t("Kad bootstrap (nodes.dat) URL")}</span><input class="input" bind:value={cfg.nodes_dat_url} /></label>
            <label class="srow"><span class="lab">{t("Data folder")}</span><input class="input" value={cfg.data_dir} readonly /></label>
          </div>
        {/if}

      </form>
      {#if dirty}
        <div class="row savebar">
          <span class="muted grow">{t("Unsaved changes")}</span>
          <button class="btn ghost" type="button" onclick={async () => { if (await confirmIt({ title: t("Discard your changes?"), body: t("Settings go back to how they were last saved."), ok: t("Discard"), no: t("Keep editing") })) load(); }}>{t("Discard")}</button>
          <button class="btn primary" type="submit" form="settings-form">{t("Save changes")}</button>
        </div>
      {/if}
    {/if}
  </section>
</main>

{#if importing}<Wizard start={1} done={() => { importing = false; load(); }} />{/if}
