<script lang="ts">
  import { lang, t } from "../lib/i18n";
  import { del, get, post } from "../lib/api";
  import { act, app, poll } from "../lib/state.svelte";
  import type { Ipv6State, LogEntry, Server } from "../lib/types";
  import ColumnHead from "../lib/ColumnHead.svelte";
  import { byNum, byText, Columns } from "../lib/columns.svelte";
  import { openMenu } from "../lib/menu.svelte";
  import { confirmIt } from "../lib/ask.svelte";
  import { copy } from "../lib/format";
  import { fail, toast } from "../lib/state.svelte";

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

  const cols = new Columns<Server>("servers", [
    { id: "name", label: "Name", always: true, sort: byText((v) => v.name || v.address) },
    { id: "address", label: "Address", width: 190, hide: "sm", sort: byText((v) => v.address) },
    { id: "users", label: "Users", width: 100, num: true, sort: byNum((v) => v.users), desc: true },
    { id: "files", label: "Files", width: 120, num: true, hide: "sm", sort: byNum((v) => v.files), desc: true },
    { id: "action", label: "", width: 190, num: true, always: true },
  ], { id: "users", dir: -1 });
  const rows = $derived(cols.sorted(servers));
  const connect = (sv: Server) => act(() => post("/servers/connect", { address: sv.address }), t("Connecting to {name}", { name: sv.name || sv.address }));
  const remove = async (sv: Server) => {
    if (await confirmIt({ title: t("Remove the server “{name}”?", { name: sv.name || sv.address }), body: t("You can add it again later with its address."), ok: t("Remove") }))
      act(() => del(`/servers/${encodeURIComponent(sv.address)}`), t("Server removed"));
  };
  const rowMenu = (e: MouseEvent, sv: Server) => openMenu(e, [
    sv.connected ? { label: t("Disconnect"), icon: "close", run: () => act(() => post("/servers/disconnect"), t("Disconnected")) }
      : { label: t("Connect"), icon: "network", run: () => connect(sv) },
    { label: t("Copy address"), icon: "copy", run: () => copy(sv.address).then(() => toast(t("Address copied")), fail) },
    "-",
    { label: t("Remove"), icon: "trash", danger: true, disabled: sv.connected, run: () => remove(sv) },
  ]);

  const time = (t: number) => new Date(t * 1000).toLocaleTimeString(lang);
  // Why peers are or are not told our IPv6 address.
  const V6: Record<Ipv6State, string> = {
    off: "Off",
    no_address: "No IPv6 address on this computer",
    never: "Not shared with others (set to never)",
    always: "Shared with others",
    unreachable: "Not shared: the server could not reach it. Open the TCP port for IPv6.",
    verified_by_server: "Shared with others: the server reached it",
    verified_by_peer: "Shared with others: another user reached it",
    waiting: "Waiting for the server to test it",
    unverified: "Not shared until a server tests it",
  };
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
          <dt>IPv6</dt><dd>{#if s?.ipv6.address}<span class="mono-path">{s.ipv6.address}</span><br />{/if}<small class="muted">{t(V6[s?.ipv6.state ?? "off"])}</small></dd>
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
    <div class="table"><table class="list" style:min-width="{cols.minWidth}px">
      <ColumnHead {cols} />
      <tbody>
        {#each rows as sv (sv.address)}
          <tr class:sel={sv.connected} oncontextmenu={(e) => rowMenu(e, sv)}>
            {#each cols.visible as c (c.id)}
              <td class={cols.cls(c)}>
                {#if c.id === "name"}<div class="name"><div><div class="t">{sv.name || sv.address}</div>{#if sv.description}<div class="sub">{sv.description}</div>{/if}</div></div>
                {:else if c.id === "address"}<span class="muted">{sv.address}</span>
                {:else if c.id === "users"}{sv.users ? sv.users.toLocaleString(lang) : "–"}
                {:else if c.id === "files"}{sv.files ? sv.files.toLocaleString(lang) : "–"}
                {:else if c.id === "action"}
                  {#if sv.connected}<span class="status dl">{t("Connected")}</span>
                  {:else}
                    <button class="btn small" onclick={() => connect(sv)}>{t("Connect")}</button>
                    <button class="btn small ghost danger" onclick={() => remove(sv)}>{t("Remove")}</button>
                  {/if}
                {/if}
              </td>
            {/each}
            {#if cols.filler}<td class="filler"></td>{/if}
          </tr>
        {:else}
          <tr><td colspan={cols.visible.length + (cols.filler ? 1 : 0)} class="empty">{t("No servers yet. openmule downloads a trusted list on first start.")}</td></tr>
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
