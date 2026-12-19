<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./lib/Icon.svelte";
  import Logo from "./lib/Logo.svelte";
  import { rate } from "./lib/format";
  import { act, addOrSearch, app, go, start, type View } from "./lib/state.svelte";
  import { post } from "./lib/api";
  import Login from "./views/Login.svelte";
  import Transfers from "./views/Transfers.svelte";
  import Search from "./views/Search.svelte";
  import Library from "./views/Library.svelte";
  import Network from "./views/Network.svelte";
  import Stats from "./views/Stats.svelte";
  import Settings from "./views/Settings.svelte";
  import Wizard from "./lib/Wizard.svelte";
  import { t } from "./lib/i18n";
  import { get } from "./lib/api";
  import type { Config } from "./lib/types";

  const nav: [View, string][] = [
    ["transfers", "Transfers"], ["search", "Search"], ["library", "Library"],
    ["network", "Network"], ["stats", "Statistics"],
  ];

  let input = $state("");
  let box: HTMLInputElement | undefined = $state();
  let menuOpen = $state(false);
  let theme = $state(localStorage.getItem("openmule.theme") ?? "auto");

  $effect(() => {
    const dark = theme === "dark" || (theme === "auto" && matchMedia("(prefers-color-scheme: dark)").matches);
    document.documentElement.dataset.theme = dark ? "dark" : "light";
    localStorage.setItem("openmule.theme", theme);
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
  $effect(() => {
    void app.view; // reload after Settings may have changed the profiles
    if (app.authorized && app.status) get<Config>("/config").then((c) => {
      cfg = c;
      if (!checked) { checked = true; setup = !c.setup_done; }
    }, () => {});
  });
  // The profile whose limits are in use now, if any.
  const profile = $derived(cfg?.profiles.find((p) => p.max_upload_kbps === cfg!.max_upload_kbps && p.max_download_kbps === cfg!.max_download_kbps
    && p.upload_slots === cfg!.upload_slots && p.max_connections === cfg!.max_connections)?.name ?? "");
  async function useProfile(name: string) {
    if (await act(() => post(`/profiles/${encodeURIComponent(name)}/use`), t("Using “{name}”", { name }))) cfg = await get<Config>("/config");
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
</script>

{#if picking || app.authorized === false || (app.offline && !app.status)}
  <Login offline={!picking && app.authorized !== false} done={() => (picking = false)} />
{:else}
  <div class="app">
    <nav class="nav" class:open={menuOpen} aria-label={t("Main")}>
      <div class="brand"><Logo /><b>openmule</b></div>
      {#each nav as [id, label] (id)}
        <a href={`#/${id}`} aria-current={app.view === id ? "page" : undefined} onclick={(e) => { e.preventDefault(); navigate(id); }}>
          <Icon name={id} />{t(label)}
          {#if id === "transfers" && s?.downloads}<span class="count">{s.downloads}</span>{/if}
          {#if id === "library" && s?.shared_files}<span class="count">{s.shared_files.toLocaleString()}</span>{/if}
        </a>
      {/each}
      <div class="spacer"></div>
      <a href="#/settings" aria-current={app.view === "settings" ? "page" : undefined} onclick={(e) => { e.preventDefault(); navigate("settings"); }}>
        <Icon name="settings" />{t("Settings")}
      </a>
      <div class="meters">
        <div class="meter"><span class="dir down">↓</span><strong>{rate(s?.download_rate ?? 0)}</strong><small>{s ? (s.connections === 1 ? t("1 connection") : t("{n} connections", { n: s.connections })) : "…"}</small></div>
        <div class="meter"><span class="dir up">↑</span><strong>{rate(s?.upload_rate ?? 0)}</strong><small>{s ? (s.shared_files === 1 ? t("1 file shared") : t("{n} files shared", { n: s.shared_files })) : "…"}</small></div>
        <div class="netstate">
          {#if app.offline}<span class="pill warn">{t("Daemon unreachable")}</span>{/if}
          {#if s?.update}<a class="pill kad" href={s.update.url} target={desktop ? undefined : "_blank"} rel="noopener">{t("openmule {v} is out", { v: s.update.version })}</a>{/if}
          {#if ed2k}<span class="pill" class:ed2k={s?.server?.high_id} class:warn={!s?.server?.high_id}>{ed2k}</span>{/if}
          {#if kad}<span class="pill" class:kad={s?.kad.connected && !s?.kad.firewalled} class:warn={!s?.kad.connected || s?.kad.firewalled}>{kad}</span>{/if}
        </div>
      </div>
    </nav>
    <div class="main">
      <header class="topbar">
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
            <select id="profile" class="input hide-sm" style="width:auto" title={t("Connection profile")} value={profile}
              onchange={(e) => useProfile(e.currentTarget.value)}>
              {#if !profile}<option value="" disabled>{t("Custom limits")}</option>{/if}
              {#each cfg.profiles as p (p.name)}<option value={p.name}>{p.name}</option>{/each}
            </select>
          {/if}
          <button class="icon-btn" aria-label={t("Pause all downloads")} title={t("Pause all downloads")}
            onclick={() => act(() => post("/downloads/pause-all"), t("All downloads paused"))}><Icon name="pause" /></button>
          <button class="icon-btn" aria-label={t("Switch theme")} title={t("Theme: {theme}", { theme })}
            onclick={() => (theme = theme === "auto" ? "dark" : theme === "dark" ? "light" : "auto")}>
            <Icon name={theme === "dark" ? "moon" : "sun"} />
          </button>
        </div>
      </header>
      {#if app.view === "transfers"}<Transfers />
      {:else if app.view === "search"}<Search />
      {:else if app.view === "library"}<Library />
      {:else if app.view === "network"}<Network />
      {:else if app.view === "stats"}<Stats />
      {:else}<Settings />{/if}
    </div>
  </div>
{/if}

{#if setup}<Wizard done={() => (setup = false)} />{/if}

<div class="toasts" aria-live="polite">
  {#each app.toasts as t (t.id)}<div class="toast" class:error={t.error}>{t.text}</div>{/each}
</div>
