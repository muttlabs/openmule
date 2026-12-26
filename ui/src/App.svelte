<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./lib/Icon.svelte";
  import Logo from "./lib/Logo.svelte";
  import { bytes, rate } from "./lib/format";
  import { act, addOrSearch, app, filterOf, go, start, toast, type Filter, type View } from "./lib/state.svelte";
  import { post } from "./lib/api";
  import Login from "./views/Login.svelte";
  import Transfers from "./views/Transfers.svelte";
  import Search from "./views/Search.svelte";
  import Library from "./views/Library.svelte";
  import People from "./views/People.svelte";
  import Network from "./views/Network.svelte";
  import Stats from "./views/Stats.svelte";
  import Settings from "./views/Settings.svelte";
  import Wizard from "./lib/Wizard.svelte";
  import ContextMenu from "./lib/ContextMenu.svelte";
  import Confirm from "./lib/Confirm.svelte";
  import FolderPicker from "./lib/FolderPicker.svelte";
  import Player from "./lib/Player.svelte";
  import { menuAt } from "./lib/menu.svelte";
  import { confirmIt } from "./lib/ask.svelte";
  import { installUpdate, local } from "./lib/desktop";
  import { lang, t } from "./lib/i18n";
  import { get } from "./lib/api";
  import type { Config } from "./lib/types";

  // Sidebar, grouped like a source list: download states, categories, sharing, tools.
  const states: [Filter, string, string][] = [
    ["all", "All", "transfers"], ["active", "Active", "down"], ["queued", "Queued", "queue"],
    ["sources", "No sources", "nosrc"], ["paused", "Paused", "pause"], ["completed", "Completed", "check"],
  ];
  const tools: [View, string][] = [["search", "Search"], ["people", "Friends"], ["network", "Network"], ["stats", "Statistics"]];
  const counts = $derived.by(() => {
    const c: Record<string, number> = { all: app.downloads.length };
    for (const d of app.downloads) {
      const f = filterOf(d);
      c[f] = (c[f] ?? 0) + 1;
      c[`cat:${d.category}`] = (c[`cat:${d.category}`] ?? 0) + 1;
    }
    return c;
  });

  let input = $state("");
  let box: HTMLInputElement | undefined = $state();
  let menuOpen = $state(false);
  const THEMES = { auto: "Match the system", light: "Light", dark: "Dark" } as const;
  const saved = localStorage.getItem("openmule.theme") ?? "";
  let theme = $state<keyof typeof THEMES>(saved in THEMES ? (saved as keyof typeof THEMES) : "auto");

  $effect(() => {
    const mq = matchMedia("(prefers-color-scheme: dark)");
    const apply = () => (document.documentElement.dataset.theme = theme === "dark" || (theme === "auto" && mq.matches) ? "dark" : "light");
    apply();
    localStorage.setItem("openmule.theme", theme);
    // "Match the system" follows it when it switches, at sunset for example.
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  });

  const s = $derived(app.status);
  const ed2k = $derived(
    !s ? null : t(s.server ? (s.server.high_id ? "eD2K High ID" : "eD2K Low ID") : s.server_connecting ? "eD2K connecting" : "eD2K offline"),
  );
  const kad = $derived(
    !s || !s.kad.enabled ? null : t(s.kad.connected ? (s.kad.firewalled ? "Kad firewalled" : "Kad open") : "Kad connecting"),
  );

  // The first-run assistant, until the daemon's config says it was done.
  // Inside the desktop app, https links are handed to the browser by the shell.
  const desktop = "__OPENMULE_URL__" in window;
  let setup = $state(false);
  // Settings → "Another openmule…" asks for the connection screen once.
  let picking = $state(sessionStorage.getItem("openmule.pick") === "1");
  sessionStorage.removeItem("openmule.pick");
  let cfg = $state<Config | null>(null);
  let checked = false;
  // Once, not on every status poll.
  const ready = $derived(!!app.authorized && !!app.status);
  $effect(() => {
    void app.view; // reload after Settings may have changed the profiles
    if (ready) get<Config>("/config").then((c) => {
      cfg = c;
      if (!checked) { checked = true; setup = !c.setup_done; }
    }, () => {});
  });
  // The profile whose limits are in use now, if any.
  const profile = $derived(cfg?.profiles.find((p) => p.max_upload_kbps === cfg!.max_upload_kbps && p.max_download_kbps === cfg!.max_download_kbps
    && p.upload_slots === cfg!.upload_slots && p.max_connections === cfg!.max_connections)?.name ?? "");
  const inForce = $derived(app.status?.scheduled || profile);
  async function useProfile(name: string) {
    if (await act(() => post(`/profiles/${encodeURIComponent(name)}/use`), t("Using “{name}”", { name }))) cfg = await get<Config>("/config");
  }

  // The desktop app installs releases itself (signed, from GitHub); elsewhere the notice links to the release.
  let updating = $state(false);
  async function update(u: { version: string; url: string }) {
    if (!(await confirmIt({ title: t("Update to openmule {v}?", { v: u.version }), danger: false, ok: t("Update and restart"), no: t("Later"),
      body: t("openmule downloads the new version, installs it and opens again. Downloads in progress carry on where they were.") }))) return;
    updating = true;
    try {
      if (!(await installUpdate())) { toast(t("You already have the latest version")); updating = false; }
    } catch (e) {
      updating = false;
      toast(t("The update could not be installed: {error}", { error: String(e) }), true);
      location.href = u.url; // the desktop shell opens web pages in the browser
    }
  }

  onMount(() => {
    start();
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        box?.focus();
      }
    };
    // Paste a link anywhere (outside text fields) to add it.
    const onPaste = (e: ClipboardEvent) => {
      const t = e.target as HTMLElement;
      if (t.closest("input, textarea")) return;
      const text = e.clipboardData?.getData("text") ?? "";
      if (/^(ed2k|magnet):/i.test(text.trim())) addOrSearch(text);
    };
    addEventListener("keydown", onKey);
    addEventListener("paste", onPaste);
    return () => { removeEventListener("keydown", onKey); removeEventListener("paste", onPaste); };
  });

  function submit(e: SubmitEvent) {
    e.preventDefault();
    addOrSearch(input);
    input = "";
  }

  function navigate(v: View) {
    menuOpen = false;
    go(v);
  }
  function show(filter: Filter, category: string | null = null) {
    app.filter = filter;
    app.category = category;
    navigate("transfers");
  }
  const on = (filter: Filter, category: string | null = null) =>
    app.view === "transfers" && app.filter === filter && app.category === category ? "page" : undefined;
</script>

{#if picking || app.authorized === false || (app.offline && !app.status)}
  <Login offline={!picking && app.authorized !== false} done={() => (picking = false)} />
{:else}
  <div class="app">
    <nav class="nav" class:open={menuOpen} aria-label={t("Main")} data-tauri-drag-region>
      <div class="brand"><Logo /><b>openmule</b></div>
      <h2>{t("Downloads")}</h2>
      {#each states as [f, label, icon] (f)}
        <a href="#/transfers" aria-current={on(f)} onclick={(e) => { e.preventDefault(); show(f); }}>
          <Icon name={icon} />{t(label)}{#if counts[f]}<span class="count">{counts[f]}</span>{/if}
        </a>
      {/each}
      {#if cfg?.categories.length}
        <h2>{t("Categories")}</h2>
        {#each cfg.categories as c, i (c.name)}
          <a href="#/transfers" aria-current={on("all", c.name)} onclick={(e) => { e.preventDefault(); show("all", c.name); }}>
            <i class="dot" style:--c={`var(--cat-${i % 6})`}></i>{c.name}{#if counts[`cat:${c.name}`]}<span class="count">{counts[`cat:${c.name}`]}</span>{/if}
          </a>
        {/each}
      {/if}
      <h2>{t("Sharing")}</h2>
      <a href="#/transfers" aria-current={on("uploading")} onclick={(e) => { e.preventDefault(); show("uploading"); }}>
        <Icon name="up" />{t("Uploading")}{#if app.uploads.active.length}<span class="count">{app.uploads.active.length}</span>{/if}
      </a>
      <a href="#/transfers" aria-current={on("waiting")} onclick={(e) => { e.preventDefault(); show("waiting"); }}>
        <Icon name="queue" />{t("Waiting queue")}{#if app.uploads.waiting.length}<span class="count">{app.uploads.waiting.length}</span>{/if}
      </a>
      <a href="#/library" aria-current={app.view === "library" ? "page" : undefined} onclick={(e) => { e.preventDefault(); navigate("library"); }}>
        <Icon name="library" />{t("Library")}{#if s?.shared_files}<span class="count">{s.shared_files.toLocaleString(lang)}</span>{/if}
      </a>
      <h2>{t("Tools")}</h2>
      {#each tools as [id, label] (id)}
        <a href={`#/${id}`} aria-current={app.view === id ? "page" : undefined} onclick={(e) => { e.preventDefault(); navigate(id); }}>
          <Icon name={id} />{t(label)}{#if id === "people" && s?.unread}<span class="count">{s.unread}</span>{/if}
        </a>
      {/each}
      <div class="spacer"></div>
      <a href="#/settings" aria-current={app.view === "settings" ? "page" : undefined} onclick={(e) => { e.preventDefault(); navigate("settings"); }}>
        <Icon name="settings" />{t("Settings")}
      </a>
    </nav>
    <div class="main">
      <header class="topbar" data-tauri-drag-region>
        <button class="icon-btn menu-btn" aria-label={t("Menu")} onclick={() => (menuOpen = !menuOpen)}><Icon name="menu" /></button>
        <form class="addbox" onsubmit={submit}>
          <Icon name="plus" />
          <label class="sr-only" for="addbox">{t("Add a link or search")}</label>
          <input id="addbox" bind:this={box} bind:value={input} placeholder={t("Paste an ed2k link, or type to search…")} autocomplete="off" />
          <kbd>⌘K</kbd>
        </form>
        <div class="right">
          {#if cfg?.profiles.length}
            <label class="sr-only" for="profile">{t("Connection profile")}</label>
            <select id="profile" class="input hide-sm" style="width:auto" title={t("Connection profile")} value={inForce}
              onchange={(e) => useProfile(e.currentTarget.value)}>
              {#if !inForce}<option value="" disabled>{t("Custom limits")}</option>{/if}
              {#each cfg.profiles as p (p.name)}<option value={p.name}>{p.name}</option>{/each}
            </select>
          {/if}
          <button class="icon-btn" aria-label={t("Pause all downloads")} title={t("Pause all downloads")}
            onclick={() => act(() => post("/downloads/pause-all"), t("All downloads paused"))}><Icon name="pause" /></button>
          <button class="icon-btn" aria-label={t("Appearance")} aria-haspopup="menu" title={t("Appearance: {theme}", { theme: t(THEMES[theme]) })}
            onclick={(e) => menuAt(e.currentTarget, (["auto", "light", "dark"] as const).map((v) => ({ label: t(THEMES[v]), checked: theme === v, run: () => (theme = v) })), true)}>
            <Icon name={theme === "dark" ? "moon" : theme === "light" ? "sun" : "contrast"} />
          </button>
        </div>
      </header>
      {#if app.view === "transfers"}<Transfers />
      {:else if app.view === "search"}<Search />
      {:else if app.view === "library"}<Library />
      {:else if app.view === "people"}<People />
      {:else if app.view === "network"}<Network />
      {:else if app.view === "stats"}<Stats />
      {:else}<Settings />{/if}
      <footer class="statusbar" role="status">
        {#if app.offline}<span class="pill warn">{t("Daemon unreachable")}</span>{/if}
        {#if ed2k}<span><i class="dot" style:--c={s?.server?.high_id ? "var(--ed2k)" : "var(--queued)"}></i><span>{ed2k}{#if s?.server}<span class="hide-sm">{" · "}{s.server.name}</span>{/if}</span></span>{/if}
        {#if kad}<span><i class="dot" style:--c={s?.kad.connected && !s?.kad.firewalled ? "var(--kad)" : "var(--queued)"}></i><span>{kad}{#if s?.kad.connected}<span class="hide-sm">{" · "}{t("{n} contacts", { n: s.kad.contacts.toLocaleString(lang) })}</span>{/if}</span></span>{/if}
        {#if s?.update}
          {#if local}<button class="linkish" disabled={updating} onclick={() => update(s.update!)}>{t(updating ? "Updating to {v}…" : "Update to openmule {v}", { v: s.update.version })}</button>
          {:else}<a href={s.update.url} target={desktop ? undefined : "_blank"} rel="noopener">{t("openmule {v} is out", { v: s.update.version })}</a>{/if}
        {/if}
        <span class="grow"></span>
        {#if s?.disk_free != null}<span class="num" class:low={s.issues.some((i) => i.code === "disk_low")} title={t("Free disk space for downloads")}>{t("{n} free", { n: bytes(s.disk_free) })}</span>{/if}
        <span class="num" title={t("Download speed")}>↓ {rate(s?.download_rate ?? 0)}</span>
        <span class="num" title={t("Upload speed")}>↑ {rate(s?.upload_rate ?? 0)}</span>
        {#if inForce}<span class="hide-sm" title={app.status?.scheduled ? t("Set by the schedule") : undefined}>{t("Profile: {name}", { name: inForce })}</span>{/if}
        <span class="keys hide-sm"><kbd>⌘K</kbd> {t("add or search")} <kbd>↑↓</kbd> {t("select")} <kbd>P</kbd> {t("pause")}</span>
      </footer>
    </div>
  </div>
{/if}

{#if setup}<Wizard done={() => (setup = false)} />{/if}

<ContextMenu />
<Player />
<FolderPicker />
<Confirm />
<svelte:window oncontextmenu={(e) => {
  // The webview's own menu (Back, Reload…) makes no sense in an app; keep it only where it helps: text fields and selected text.
  const el = e.target as HTMLElement;
  if (!el.closest?.("input, textarea, [contenteditable]") && !getSelection()?.toString()) e.preventDefault();
}} />

<div class="toasts" aria-live="polite">
  {#each app.toasts as t (t.id)}<div class="toast" class:error={t.error}>{t.text}</div>{/each}
</div>
