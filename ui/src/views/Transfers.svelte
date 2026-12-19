<script lang="ts">
  import { del, get, post, put } from "../lib/api";
  import { bytes, copy, duration, ftype, rate } from "../lib/format";
  import { act, app, fail, poll, toast } from "../lib/state.svelte";
  import Trail from "../lib/Trail.svelte";
  import Icon from "../lib/Icon.svelte";
  import Notes from "../lib/Notes.svelte";
  import Priority from "../lib/Priority.svelte";
  import type { Config, Download, Uploads } from "../lib/types";

  type Tab = "downloading" | "uploading" | "waiting" | "completed";
  let tab = $state<Tab>("downloading");
  let downloads = $state<Download[]>([]);
  let uploads = $state<Uploads>({ active: [], waiting: [] });
  let selected = $state<string | null>(null);
  let detail = $state<Download | null>(null);

  let cats = $state<string[]>([]);
  let cat = $state<string | null>(null);
  get<Config>("/config").then((c) => (cats = c.categories.map((x) => x.name)), () => {});

  const done = (d: Download) => d.status === "complete";
  const shown = $derived(cat === null ? downloads : downloads.filter((d) => d.category === cat));
  const active = $derived(shown.filter((d) => !done(d)));
  const completed = $derived(shown.filter(done));
  const totalRate = $derived(active.reduce((n, d) => n + d.rate, 0));
  const left = $derived(active.reduce((n, d) => n + (d.size - d.completed), 0));

  async function load() {
    try {
      [downloads, uploads] = await Promise.all([get<Download[]>("/downloads"), get<Uploads>("/uploads")]);
      if (selected) detail = await get<Download>(`/downloads/${selected}`).catch(() => null);
      if (!detail) selected = null;
    } catch (e) { /* the shell shows connection problems */ }
  }

  $effect(() => poll(load));
  $effect(() => { app.tick; load(); });

  function open(d: Download) {
    selected = d.hash;
    get<Download>(`/downloads/${d.hash}`).then((r) => (detail = r), fail);
  }

  function statusText(d: Download): [string, string] {
    switch (d.status) {
      case "paused": return ["p", "Paused"];
      case "error": return ["q", d.error ?? "Error"];
      case "completing": return ["dl", "Finishing…"];
      case "complete": return ["done", "Complete"];
    }
    if (d.rate > 0 && d.eta_secs != null) return ["dl", `${duration(d.eta_secs)} left`];
    if (d.queued_sources > 0) return ["q", `In ${d.queued_sources} queue${d.queued_sources > 1 ? "s" : ""}`];
    return ["q", d.hint ?? "Looking for sources"];
  }

  const action = (d: Download, a: "pause" | "resume") =>
    act(() => post(`/downloads/${d.hash}/${a}`), a === "pause" ? `Paused ${d.name}` : `Resumed ${d.name}`);

  async function cancel(d: Download) {
    if (!confirm(`Cancel "${d.name}" and delete what was downloaded?`)) return;
    await act(() => del(`/downloads/${d.hash}`), `Cancelled ${d.name}`);
    selected = null;
    detail = null;
  }

  const copyLink = (link: string) => copy(link).then(() => toast("Link copied"), fail);

  const stateLabel: Record<string, string> = {
    idle: "Waiting", connecting: "Connecting", asking: "Asking", queued: "In queue",
    downloading: "Sending to you", no_needed_parts: "Has nothing new", failed: "Unreachable",
  };
</script>

<main class="content">
  <section class="pane">
    <div class="pagehead">
      <div>
        <h1>Transfers</h1>
        <p>
          {#if active.length}
            {active.length} download{active.length > 1 ? "s" : ""}, {active.filter((d) => d.rate > 0).length} active.
            {#if totalRate > 0}Done in {duration(left / totalRate)}.{/if}
          {:else}Nothing downloading. Paste a link or search to start.{/if}
        </p>
      </div>
      <div class="actions">
        {#if tab === "downloading" && active.some((d) => d.status === "paused")}
          <button class="btn" onclick={() => act(() => post("/downloads/resume-all"), "All downloads resumed")}>Resume all</button>
        {/if}
        {#if tab === "completed" && completed.length}
          <button class="btn" onclick={() => act(() => post<{ removed: number }>("/downloads/clear-completed"), (r) => `Cleared ${r.removed}`)}>Clear completed</button>
        {/if}
      </div>
    </div>
    <div class="tabs" role="tablist">
      <button role="tab" aria-selected={tab === "downloading"} onclick={() => (tab = "downloading")}>Downloading<span class="n">{active.length}</span></button>
      <button role="tab" aria-selected={tab === "uploading"} onclick={() => (tab = "uploading")}>Uploading<span class="n">{uploads.active.length}</span></button>
      <button role="tab" aria-selected={tab === "waiting"} onclick={() => (tab = "waiting")}>Waiting queue<span class="n">{uploads.waiting.length}</span></button>
      <button role="tab" aria-selected={tab === "completed"} onclick={() => (tab = "completed")}>Completed<span class="n">{completed.length}</span></button>
    </div>

    {#if cats.length && (tab === "downloading" || tab === "completed")}
      <div class="chips" style="margin-bottom:10px" aria-label="Category">
        <button class="chip" class:on={cat === null} onclick={() => (cat = null)}>All</button>
        {#each cats as c (c)}<button class="chip" class:on={cat === c} onclick={() => (cat = c)}>{c}</button>{/each}
        <button class="chip" class:on={cat === ""} onclick={() => (cat = "")}>No category</button>
      </div>
    {/if}
    {#if tab === "downloading" || tab === "completed"}
      {@const list = tab === "downloading" ? active : completed}
      {#if list.length === 0}
        <div class="table empty">
          <h3>{tab === "downloading" ? "No downloads yet" : "Nothing completed yet"}</h3>
          <p>Paste an <code>ed2k://</code> link anywhere, or type a search in the box above.</p>
        </div>
      {:else}
        <div class="table"><table>
          <thead><tr><th>Name</th><th class="hide-sm">Parts</th><th class="num">Speed</th><th class="num hide-sm">Sources</th><th>Status</th></tr></thead>
          <tbody>
            {#each list as d (d.hash)}
              {@const [cls, label] = ftype(d.name)}
              {@const [sc, st] = statusText(d)}
              <tr class="click" class:sel={selected === d.hash} onclick={() => open(d)}>
                <td><div class="name"><span class="ftype {cls}">{label}</span><div><div class="t" title={d.name}>{d.name}</div><div class="sub">{bytes(d.size)}</div></div></div></td>
                <td class="hide-sm"><div class="prog"><Trail parts={d.parts} /><small>{Math.floor(d.progress * 100)}% · {bytes(d.completed)} of {bytes(d.size)}</small></div></td>
                <td class="num">{rate(d.rate)}</td>
                <td class="num hide-sm">{d.active_sources} <span class="muted">/ {d.sources}</span></td>
                <td><span class="status {sc}" title={st}>{st}</span></td>
              </tr>
            {/each}
          </tbody>
        </table></div>
        <div class="legend">
          <span style="--c:var(--part-done)">Downloaded</span>
          <span style="--c:var(--part-active)">Partly downloaded</span>
          <span style="--c:var(--part-none)">Still missing</span>
        </div>
      {/if}
    {:else}
      {@const list = tab === "uploading" ? uploads.active : uploads.waiting}
      {#if list.length === 0}
        <div class="table empty">
          <h3>{tab === "uploading" ? "Nobody is downloading from you right now" : "Nobody is waiting"}</h3>
          <p>Others get your shared files from here. Sharing more helps everyone (and earns you credits).</p>
        </div>
      {:else}
        <div class="table"><table>
          <thead><tr><th>File</th><th>User</th><th class="hide-sm">Client</th><th class="num">{tab === "uploading" ? "Sent" : "Waiting"}</th>{#if tab === "waiting"}<th class="num">Rank</th>{/if}</tr></thead>
          <tbody>
            {#each list as u (u.address + u.file)}
              <tr>
                <td><div class="name"><div class="t" title={u.file_name}>{u.file_name}</div></div></td>
                <td>{u.nick || u.address}</td>
                <td class="hide-sm muted">{u.software}</td>
                <td class="num">{tab === "uploading" ? bytes(u.transferred) : duration(u.waiting_secs)}</td>
                {#if tab === "waiting"}<td class="num">{u.rank}</td>{/if}
              </tr>
            {/each}
          </tbody>
        </table></div>
      {/if}
    {/if}
  </section>

  {#if detail}
    {@const d = detail}
    <aside class="drawer" aria-label="Download details">
      <div class="row">
        <h2 style="word-break:break-word">{d.name}</h2>
        <button class="icon-btn close" aria-label="Close details" onclick={() => { selected = null; detail = null; }}><Icon name="close" /></button>
      </div>
      {#if d.hint || d.error}<p class="muted" style="margin:0">{d.error ?? d.hint}</p>{/if}
      <Trail parts={d.parts} big max={48} />
      <dl class="kv">
        <dt>Progress</dt><dd>{(d.progress * 100).toFixed(1)}% · {bytes(d.completed)} of {bytes(d.size)}</dd>
        <dt>Remaining</dt><dd>{bytes(d.size - d.completed)}{#if d.eta_secs != null && d.rate > 0} · about {duration(d.eta_secs)}{/if}</dd>
        <dt>Parts</dt><dd>{[...d.parts].filter((c) => c === "#").length} of {d.parts.length} complete</dd>
        {#if d.corrupted_parts}<dt>Repaired</dt><dd>{d.corrupted_parts} corrupt part{d.corrupted_parts > 1 ? "s" : ""} downloaded again</dd>{/if}
        <dt>Speed</dt><dd>{rate(d.rate)}</dd>
        <dt>Sources</dt><dd>{d.active_sources} sending, {d.queued_sources} queued, {d.sources} known</dd>
        {#if d.status !== "complete"}<dt>Priority</dt><dd><Priority path={`/downloads/${d.hash}/priority`} value={d.priority} now={d.priority_now} /></dd>{/if}
        {#if d.status !== "complete" && cats.length}<dt>Category</dt><dd>
          <select class="input" style="width:auto" aria-label="Category" value={d.category}
            onchange={(e) => act(() => put(`/downloads/${d.hash}/category`, { category: e.currentTarget.value }), "Category changed")}>
            <option value="">None</option>
            {#each cats as c (c)}<option value={c}>{c}</option>{/each}
          </select></dd>{/if}
        {#if d.status !== "complete"}<dt>Order</dt><dd><label title="Gets the first and last parts first, then the rest in order, so you can start playing it early."><input type="checkbox" checked={d.preview} onchange={(e) => act(() => put(`/downloads/${d.hash}/preview`, { preview: e.currentTarget.checked }), e.currentTarget.checked ? "Downloading in order for preview" : "Back to rarest parts first")} /> In order, for preview</label></dd>{/if}
        <dt>Hash</dt><dd style="font-family:ui-monospace,monospace;font-size:11.5px">{d.hash}</dd>
      </dl>
      {#if d.source_list?.length}
        <div class="section"><h3>Sources</h3>
          <div class="sources">
            {#each d.source_list.slice(0, 40) as src (src.address)}
              <div>
                <span class="flag">{src.state === "downloading" ? "↓" : src.state === "queued" ? "⧗" : "·"}</span>
                <span title={src.address}>{src.software || src.address}</span>
                <span class="muted">{stateLabel[src.state] ?? src.state}{src.state === "queued" && src.queue_rank ? ` #${src.queue_rank}` : ""}</span>
              </div>
            {/each}
          </div>
        </div>
      {/if}
      <Notes hash={d.hash} />
      <div class="actions">
        {#if d.status === "downloading"}<button class="btn" onclick={() => action(d, "pause")}>Pause</button>{/if}
        {#if d.status === "paused" || d.status === "error"}<button class="btn primary" onclick={() => action(d, "resume")}>Resume</button>{/if}
        <button class="btn ghost" onclick={() => copyLink(d.link)}>Copy link</button>
        {#if d.status !== "complete"}<button class="btn ghost danger" onclick={() => cancel(d)}>Cancel</button>{/if}
      </div>
    </aside>
  {/if}
</main>
