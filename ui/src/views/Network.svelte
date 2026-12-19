<script lang="ts">
  import { del, get, post } from "../lib/api";
  import { act, app, poll } from "../lib/state.svelte";
  import type { LogEntry, Server } from "../lib/types";

  let servers = $state<Server[]>([]);
  let logs = $state<LogEntry[]>([]);
  let address = $state("");
  let showLog = $state(false);
  const s = $derived(app.status);

  async function load() {
    try {
      [servers, logs] = await Promise.all([get<Server[]>("/servers"), get<LogEntry[]>("/logs")]);
    } catch { /* shell shows it */ }
  }
  $effect(() => poll(load, 3000));
  $effect(() => { app.tick; load(); });

  async function addServer(e: SubmitEvent) {
    e.preventDefault();
    const v = address.trim();
    if (!v) return;
    const body = /^https?:/i.test(v) ? { url: v } : { address: v };
    await act(() => post("/servers", body), /^https?:/i.test(v) ? "Server list imported" : "Server added");
    address = "";
  }

  const time = (t: number) => new Date(t * 1000).toLocaleTimeString();
</script>

<main class="content">
  <section class="pane">
    <div class="pagehead">
      <div><h1>Network</h1><p>openmule uses eD2K servers and the serverless Kad network together.</p></div>
    </div>

    {#if s?.issues.length}
      <div class="issues">
        {#each s.issues as i (i.code)}
          <div class="issue"><div><strong>{i.message}</strong><p>{i.fix}</p></div></div>
        {/each}
      </div>
    {/if}

    <div class="grid" style="grid-template-columns:repeat(auto-fit,minmax(280px,1fr))">
      <div class="panel">
        <h2>eD2K server</h2>
        {#if s?.server}
          <div class="big-num" style="font-size:20px">{s.server.name || s.server.address}</div>
          <p class="muted" style="margin:6px 0 12px">
            {s.server.high_id ? "High ID: others can connect to you." : "Low ID: others cannot connect to you directly. Open the ports to get a High ID."}
            {s.server.users.toLocaleString()} users, {s.server.files.toLocaleString()} files.
          </p>
          <button class="btn" onclick={() => act(() => post("/servers/disconnect"), "Disconnected")}>Disconnect</button>
        {:else}
          <p class="muted" style="margin:0 0 12px">{s?.server_connecting ? "Connecting to a server…" : "Not connected."}</p>
          <button class="btn primary" onclick={() => act(() => post("/servers/connect", {}), "Connecting…")}>Connect</button>
        {/if}
      </div>
      <div class="panel">
        <h2>Kad</h2>
        {#if !s?.kad.enabled}
          <p class="muted" style="margin:0">Kad is turned off in Settings.</p>
        {:else}
          <div class="big-num" style="font-size:20px">{s.kad.connected ? (s.kad.firewalled ? "Connected, firewalled" : "Connected") : "Connecting…"}</div>
          <p class="muted" style="margin:6px 0 0">{s.kad.alive} of {s.kad.contacts} known contacts responding.</p>
        {/if}
      </div>
      <div class="panel">
        <h2>Your client</h2>
        <dl class="kv">
          <dt>Name</dt><dd>{s?.nick}</dd>
          <dt>Ports</dt><dd>TCP {s?.tcp_port} · UDP {s?.udp_port}</dd>
          <dt>Connections</dt><dd>{s?.connections}</dd>
          <dt>Version</dt><dd>openmule {s?.version}</dd>
        </dl>
      </div>
    </div>

    <div class="pagehead"><div><h2 style="margin:0;font:600 16px var(--font-ui)">Servers</h2></div>
      <form class="actions" onsubmit={addServer}>
        <input class="input" bind:value={address} placeholder="host:port or server.met URL" aria-label="Server address or list URL" />
        <button class="btn" type="submit">Add</button>
      </form>
    </div>
    <div class="table"><table>
      <thead><tr><th>Name</th><th class="hide-sm">Address</th><th class="num">Users</th><th class="num hide-sm">Files</th><th></th></tr></thead>
      <tbody>
        {#each servers as sv (sv.address)}
          <tr class:sel={sv.connected}>
            <td><div class="name"><div><div class="t">{sv.name || sv.address}</div>{#if sv.description}<div class="sub">{sv.description}</div>{/if}</div></div></td>
            <td class="hide-sm muted">{sv.address}</td>
            <td class="num">{sv.users ? sv.users.toLocaleString() : "–"}</td>
            <td class="num hide-sm">{sv.files ? sv.files.toLocaleString() : "–"}</td>
            <td class="num">
              {#if sv.connected}<span class="status dl">Connected</span>
              {:else}
                <button class="btn small" onclick={() => act(() => post("/servers/connect", { address: sv.address }), `Connecting to ${sv.name || sv.address}`)}>Connect</button>
                <button class="btn small ghost danger" onclick={() => act(() => del(`/servers/${encodeURIComponent(sv.address)}`), "Server removed")}>Remove</button>
              {/if}
            </td>
          </tr>
        {:else}
          <tr><td colspan="5" class="empty">No servers yet. openmule downloads a trusted list on first start.</td></tr>
        {/each}
      </tbody>
    </table></div>

    <div class="panel">
      <div class="row"><h2 style="margin:0">Log</h2><button class="btn small ghost" style="margin-left:auto" onclick={() => (showLog = !showLog)}>{showLog ? "Hide" : "Show"}</button></div>
      {#if showLog}
        <div class="log" style="margin-top:10px">
          {#each [...logs].reverse() as l, i (i)}<div class={l.level}><time>{time(l.time)}</time>{l.message}</div>{/each}
        </div>
      {/if}
    </div>
  </section>
</main>
