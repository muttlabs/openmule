<script lang="ts">
  // First-run assistant: name, eMule/aMule import, folders, reachability.
  import { get, post, put } from "./api";
  import { act, app } from "./state.svelte";
  import type { Config } from "./types";
  import { t } from "./i18n";
  import FolderButton from "./FolderButton.svelte";

  let { done, start = 0 }: { done: () => void; start?: number } = $props();
  type Profile = { path: string; client: string };
  type Report = { identity: boolean; credits: number; servers: number; known_files: number; shared_dirs: number; downloads: number; restart_required: boolean; notes: string[] };

  // svelte-ignore state_referenced_locally
  let step = $state(start);
  let cfg = $state<Config | null>(null);
  let shared = $state("");
  let profiles = $state<Profile[]>([]);
  let identity = $state(true);
  let downloads = $state(true);
  let settings = $state(true);
  let report = $state<Report | null>(null);
  let busy = $state(false);

  let nick = "";
  const lines = (text: string) => text.split("\n").map((l) => l.trim()).filter(Boolean);

  get<Config>("/config").then((c) => { cfg = c; nick = c.nick; shared = c.shared_dirs.join("\n"); });
  get<Profile[]>("/import/profiles").then((p) => (profiles = p), () => {});

  async function importProfile(p: Profile) {
    busy = true;
    report = (await act(() => post<Report>("/import", { path: p.path, identity, downloads, settings }))) ?? null;
    busy = false;
    if (!report || !cfg) return;
    const c = await get<Config>("/config");
    // What was typed in the assistant stays; the folders are the imported ones and those.
    if (cfg.nick !== nick) c.nick = cfg.nick;
    shared = [...new Set([...lines(shared), ...c.shared_dirs])].join("\n");
    cfg = c;
  }

  async function finish() {
    if (!cfg) return;
    const body = { ...cfg, shared_dirs: lines(shared), setup_done: true };
    if (await act(() => put("/config", body), t("All set"))) done();
  }
  const s = $derived(app.status);
</script>

<div class="wizard-back">
  <div class="wizard panel grid" role="dialog" aria-modal="true" aria-labelledby="wiz-title">
    {#if !cfg}
      <p class="muted">{t("Loading…")}</p>
    {:else if step === 0}
      <h1 id="wiz-title">{t("Welcome to openmule")}</h1>
      <p>{t("A few questions and you are ready to share on the eD2K and Kad networks.")}</p>
      <label class="field"><span>{t("Your name on the network")}</span><input class="input" bind:value={cfg.nick} /></label>
      <div class="row"><button class="btn ghost" onclick={finish}>{t("Skip setup")}</button><span style="flex:1"></span><button class="btn primary" onclick={() => (step = profiles.length ? 1 : 2)}>{t("Next")}</button></div>
    {:else if step === 1}
      <h1 id="wiz-title">{t("Coming from eMule or aMule?")}</h1>
      <p>{t("Bring your credits, servers, already hashed files, shared folders and unfinished downloads. Close the other client first.")}</p>
      <label><input type="checkbox" bind:checked={identity} /> {t("Keep my identity (others keep the credits they gave me; needs a restart)")}</label>
      <label><input type="checkbox" bind:checked={downloads} /> {t("Move my unfinished downloads here")}</label>
      <label><input type="checkbox" bind:checked={settings} /> {t("Use the same name, ports and speed limits")}</label>
      {#if !profiles.length}<p class="muted">{t("No eMule or aMule profile found on this computer.")}</p>{/if}
      {#each profiles as p (p.path)}
        <div class="row" style="gap:8px"><span style="flex:1"><b>{p.client}</b> <span class="muted">{p.path}</span></span>
          <button class="btn" disabled={busy || !!report} onclick={() => importProfile(p)}>{t("Import")}</button></div>
      {/each}
      {#if report}
        <p>{t("Imported {credits} credits, {servers} servers, {known} known files, {dirs} shared folders and {downloads} downloads.", { credits: report.credits, servers: report.servers, known: report.known_files, dirs: report.shared_dirs, downloads: report.downloads })}
          {#if report.restart_required}<b>{t("Restart openmule when you finish, to use all of it.")}</b>{/if}</p>
        {#each report.notes as n (n)}<small class="muted">{n}</small>{/each}
      {/if}
      <div class="row"><button class="btn ghost" onclick={() => (step = 0)}>{t("Back")}</button><span style="flex:1"></span><button class="btn primary" onclick={() => (step = 2)}>{t(report ? "Next" : "Skip")}</button></div>
    {:else if step === 2}
      <h1 id="wiz-title">{t("Your folders")}</h1>
      <label class="field"><span>{t("Finished downloads go to")}</span><input class="input" bind:value={cfg.incoming_dir} /></label>
      <label class="field"><span>{t("Folders to share (one per line, optional)")}</span><textarea class="input" rows="3" bind:value={shared} placeholder="/home/me/Shared"></textarea>
        <small>{t("Sharing earns credits, so others let you download sooner. Avoid sharing your whole home folder.")}</small></label>
      <div><FolderButton label={t("Add a folder…")} onpick={(p) => (shared = [...lines(shared), p].join("\n"))} /></div>
      <div class="row"><button class="btn ghost" onclick={() => (step = profiles.length ? 1 : 0)}>{t("Back")}</button><span style="flex:1"></span><button class="btn primary" onclick={() => (step = 3)}>{t("Next")}</button></div>
    {:else}
      <h1 id="wiz-title">{t("Reachability")}</h1>
      <p>{t("Others reach you faster with open ports (a High ID). openmule asks your router to open them (UPnP, PCP or NAT-PMP).")}</p>
      <label><input type="checkbox" bind:checked={cfg.upnp} /> {t("Open ports on the router automatically")}</label>
      <p class="muted">{t("Ports: TCP {tcp}, UDP {udp}.", { tcp: cfg.tcp_port, udp: cfg.udp_port })}
        {#if s?.server}{t(s.server.high_id ? "Server: High ID ✓." : "Server: Low ID.")}{/if}
        {#if s?.kad.connected}{t(s.kad.firewalled ? "Kad: firewalled." : "Kad: open ✓.")}{/if}
        {t("If you stay on Low ID, forward these ports on your router; the Network page explains how.")}</p>
      <div class="row"><button class="btn ghost" onclick={() => (step = 2)}>{t("Back")}</button><span style="flex:1"></span><button class="btn primary" onclick={finish}>{t("Finish")}</button></div>
    {/if}
  </div>
</div>

<style>
  .wizard-back { position: fixed; inset: 0; background: rgb(0 0 0 / 0.45); display: grid; place-items: center; z-index: 50; padding: 16px; }
  .wizard { width: min(560px, 100%); max-height: 90vh; overflow: auto; background: var(--bg); }
  .wizard h1 { margin: 0; font-size: 20px; }
  .wizard p { margin: 0; }
</style>
