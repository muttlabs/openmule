<script lang="ts">
  // First-run assistant: name, eMule/aMule import, folders, reachability.
  import { get, post, put } from "./api";
  import { act, app } from "./state.svelte";
  import type { Config } from "./types";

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
  let report = $state<Report | null>(null);
  let busy = $state(false);

  get<Config>("/config").then((c) => { cfg = c; shared = c.shared_dirs.join("\n"); });
  get<Profile[]>("/import/profiles").then((p) => (profiles = p), () => {});

  async function importProfile(p: Profile) {
    busy = true;
    report = (await act(() => post<Report>("/import", { path: p.path, identity, downloads }))) ?? null;
    busy = false;
    if (report) cfg = await get<Config>("/config");
  }

  async function finish() {
    if (!cfg) return;
    const body = { ...cfg, shared_dirs: shared.split("\n").map((l) => l.trim()).filter(Boolean), setup_done: true };
    if (await act(() => put("/config", body), "All set")) done();
  }
  const s = $derived(app.status);
</script>

<div class="wizard-back">
  <div class="wizard panel grid" role="dialog" aria-modal="true" aria-labelledby="wiz-title">
    {#if !cfg}
      <p class="muted">Loading…</p>
    {:else if step === 0}
      <h1 id="wiz-title">Welcome to openmule</h1>
      <p>A few questions and you are ready to share on the eD2K and Kad networks.</p>
      <label class="field"><span>Your name on the network</span><input class="input" bind:value={cfg.nick} /></label>
      <div class="row"><button class="btn ghost" onclick={finish}>Skip setup</button><span style="flex:1"></span><button class="btn primary" onclick={() => (step = profiles.length ? 1 : 2)}>Next</button></div>
    {:else if step === 1}
      <h1 id="wiz-title">Coming from eMule or aMule?</h1>
      <p>Bring your credits, servers, already hashed files, shared folders and unfinished downloads. Close the other client first.</p>
      <label><input type="checkbox" bind:checked={identity} /> Keep my identity (others keep the credits they gave me; needs a restart)</label>
      <label><input type="checkbox" bind:checked={downloads} /> Move my unfinished downloads here</label>
      {#if !profiles.length}<p class="muted">No eMule or aMule profile found on this computer.</p>{/if}
      {#each profiles as p (p.path)}
        <div class="row" style="gap:8px"><span style="flex:1"><b>{p.client}</b> <span class="muted">{p.path}</span></span>
          <button class="btn" disabled={busy || !!report} onclick={() => importProfile(p)}>Import</button></div>
      {/each}
      {#if report}
        <p>Imported {report.credits} credits, {report.servers} servers, {report.known_files} known files, {report.shared_dirs} shared folders and {report.downloads} downloads.
          {#if report.restart_required}<b>Restart openmule when you finish</b> to use your old identity.{/if}</p>
        {#each report.notes as n (n)}<small class="muted">{n}</small>{/each}
      {/if}
      <div class="row"><button class="btn ghost" onclick={() => (step = 0)}>Back</button><span style="flex:1"></span><button class="btn primary" onclick={() => (step = 2)}>{report ? "Next" : "Skip"}</button></div>
    {:else if step === 2}
      <h1 id="wiz-title">Your folders</h1>
      <label class="field"><span>Finished downloads go to</span><input class="input" bind:value={cfg.incoming_dir} /></label>
      <label class="field"><span>Folders to share (one per line, optional)</span><textarea class="input" rows="3" bind:value={shared} placeholder="/home/me/Shared"></textarea>
        <small>Sharing earns credits, so others let you download sooner. Avoid sharing your whole home folder.</small></label>
      <div class="row"><button class="btn ghost" onclick={() => (step = profiles.length ? 1 : 0)}>Back</button><span style="flex:1"></span><button class="btn primary" onclick={() => (step = 3)}>Next</button></div>
    {:else}
      <h1 id="wiz-title">Reachability</h1>
      <p>Others reach you faster with open ports (a <i>High ID</i>). openmule asks your router to open them (UPnP, PCP or NAT-PMP).</p>
      <label><input type="checkbox" bind:checked={cfg.upnp} /> Open ports on the router automatically</label>
      <p class="muted">Ports: TCP {cfg.tcp_port}, UDP {cfg.udp_port}.
        {#if s?.server}Server: {s.server.high_id ? "High ID ✓" : "Low ID"}.{/if}
        {#if s?.kad.connected}Kad: {s.kad.firewalled ? "firewalled" : "open ✓"}.{/if}
        If you stay on Low ID, forward these ports on your router; the Network page explains how.</p>
      <div class="row"><button class="btn ghost" onclick={() => (step = 2)}>Back</button><span style="flex:1"></span><button class="btn primary" onclick={finish}>Finish</button></div>
    {/if}
  </div>
</div>

<style>
  .wizard-back { position: fixed; inset: 0; background: rgb(0 0 0 / 0.45); display: grid; place-items: center; z-index: 50; padding: 16px; }
  .wizard { width: min(560px, 100%); max-height: 90vh; overflow: auto; background: var(--bg); }
  .wizard h1 { margin: 0; font-size: 20px; }
  .wizard p { margin: 0; }
</style>
