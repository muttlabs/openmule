<script lang="ts">
  import { lang, t } from "../lib/i18n";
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
    await act(() => post("/servers", body), t(/^https?:/i.test(v) ? "Server list imported" : "Server added"));
    address = "";
  }

  const time = (t: number) => new Date(t * 1000).toLocaleTimeString(lang);
</script>

<main class="content">
  <section class="pane">
    <div class="pagehead">
      <div><h1>{t("Network")}</h1><p>{t("openmule uses eD2K servers and the serverless Kad network together.")}</p></div>
    </div>

    {#if s?.issues.length}
      <div class="issues">
        {#each s.issues as i (i.code)}
          <div class="issue"><div><strong>{t(i.message)}</strong><p>{t(i.fix)}</p></div></div>
        {/each}
      </div>
    {/if}

    <div class="grid" style="grid-template-columns:repeat(auto-fit,minmax(280px,1fr))">
      <div class="panel">
        <h2>{t("eD2K server")}</h2>
        {#if s?.server}
          <div class="big-num" style="font-size:20px">{s.server.name || s.server.address}</div>
          <p class="muted" style="margin:6px 0 12px">
            {t(s.server.high_id ? "High ID: others can connect to you." : "Low ID: others cannot connect to you directly. Open the ports to get a High ID.")}
            {t("{users} users, {files} files.", { users: s.server.users.toLocaleString(lang), files: s.server.files.toLocaleString(lang) })}
          </p>
          <button class="btn" onclick={() => act(() => post("/servers/disconnect"), t("Disconnected"))}>{t("Disconnect")}</button>
        {:else}
          <p class="muted" style="margin:0 0 12px">{t(s?.server_connecting ? "Connecting to a server…" : "Not connected.")}</p>
          <button class="btn primary" onclick={() => act(() => post("/servers/connect", {}), t("Connecting…"))}>{t("Connect")}</button>
        {/if}
      </div>
      <div class="panel">
        <h2>Kad</h2>
        {#if !s?.kad.enabled}
          <p class="muted" style="margin:0">{t("Kad is turned off in Settings.")}</p>
        {:else}
          <div class="big-num" style="font-size:20px">{t(s.kad.connected ? (s.kad.firewalled ? "Connected, firewalled" : "Connected") : "Connecting…")}</div>
          <p class="muted" style="margin:6px 0 0">{t("{alive} of {known} known contacts responding.", { alive: s.kad.alive, known: s.kad.contacts })}</p>
        {/if}
      </div>
      <div class="panel">
        <h2>{t("Your client")}</h2>
        <dl class="kv">
          <dt>{t("Name")}</dt><dd>{s?.nick}</dd>
          <dt>{t("Ports")}</dt><dd>TCP {s?.tcp_port} · UDP {s?.udp_port}</dd>
          <dt>{t("Connections")}</dt><dd>{s?.connections}</dd>
          <dt>{t("Version")}</dt><dd>openmule {s?.version}</dd>
        </dl>
      </div>
    </div>

    <div class="pagehead"><div><h2 style="margin:0;font:600 16px var(--font-ui)">{t("Servers")}</h2></div>
      <form class="actions" onsubmit={addServer}>
        <input class="input" style="width:280px" bind:value={address} placeholder={t("host:port or server.met URL")} aria-label={t("Server address or list URL")} />
        <button class="btn" type="submit">{t("Add")}</button>
      </form>
    </div>
    <div class="table"><table>
      <thead><tr><th>{t("Name")}</th><th class="hide-sm">{t("Address")}</th><th class="num">{t("Users")}</th><th class="num hide-sm">{t("Files")}</th><th></th></tr></thead>
      <tbody>
        {#each servers as sv (sv.address)}
          <tr class:sel={sv.connected}>
            <td class="fill"><div class="name"><div><div class="t">{sv.name || sv.address}</div>{#if sv.description}<div class="sub">{sv.description}</div>{/if}</div></div></td>
            <td class="hide-sm muted">{sv.address}</td>
            <td class="num">{sv.users ? sv.users.toLocaleString(lang) : "–"}</td>
            <td class="num hide-sm">{sv.files ? sv.files.toLocaleString(lang) : "–"}</td>
            <td class="num">
              {#if sv.connected}<span class="status dl">{t("Connected")}</span>
              {:else}
                <button class="btn small" onclick={() => act(() => post("/servers/connect", { address: sv.address }), t("Connecting to {name}", { name: sv.name || sv.address }))}>{t("Connect")}</button>
                <button class="btn small ghost danger" onclick={() => act(() => del(`/servers/${encodeURIComponent(sv.address)}`), t("Server removed"))}>{t("Remove")}</button>
              {/if}
            </td>
          </tr>
        {:else}
          <tr><td colspan="5" class="empty">{t("No servers yet. openmule downloads a trusted list on first start.")}</td></tr>
        {/each}
      </tbody>
    </table></div>

    <div class="panel">
      <div class="row"><h2 style="margin:0">{t("Log")}</h2><button class="btn small ghost" style="margin-left:auto" onclick={() => (showLog = !showLog)}>{t(showLog ? "Hide" : "Show")}</button></div>
      {#if showLog}
        <div class="log" style="margin-top:10px">
          {#each [...logs].reverse() as l, i (i)}<div class={l.level}><time>{time(l.time)}</time>{t(l.message)}</div>{/each}
        </div>
      {/if}
    </div>
  </section>
</main>
