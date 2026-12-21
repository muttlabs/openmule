<script lang="ts">
  import { onMount } from "svelte";
  import { lang, t } from "../lib/i18n";
  import { del, get, post, put } from "../lib/api";
  import { bytes, copy, duration, flag, ftype, rate } from "../lib/format";
  import { act, app, fail, filterOf, poll, toast, type Filter } from "../lib/state.svelte";
  import Trail from "../lib/Trail.svelte";
  import Icon from "../lib/Icon.svelte";
  import Notes from "../lib/Notes.svelte";
  import Priority from "../lib/Priority.svelte";
  import ColumnHead from "../lib/ColumnHead.svelte";
  import { byNum, byText, Columns } from "../lib/columns.svelte";
  import { openMenu, type MenuItem } from "../lib/menu.svelte";
  import { confirmIt } from "../lib/ask.svelte";
  import { local, openFile, openPath, reveal } from "../lib/desktop";
  import type { Config, Download, Priority as Prio, Upload } from "../lib/types";

  let selected = $state<string | null>(null);
  let detail = $state<Download | null>(null);
  let tab = $state<"general" | "sources" | "notes">("general");
  let filter = $state("");

  let cfg = $state<Config | null>(null);
  get<Config>("/config").then((c) => (cfg = c), () => {});
  const cats = $derived(cfg?.categories.map((x) => x.name) ?? []);
  // Where a download's file goes when it is done.
  const incoming = (d: Download) => cfg?.categories.find((c) => c.name === d.category)?.incoming_dir || cfg?.incoming_dir;

  const TITLE: Record<Filter, string> = {
    all: "All downloads", active: "Active", queued: "Queued", sources: "No sources",
    paused: "Paused", completed: "Completed", uploading: "Uploading", waiting: "Waiting queue",
  };
  const uploadsView = $derived(app.filter === "uploading" || app.filter === "waiting");
  const list = $derived(app.downloads.filter((d) =>
    (app.filter === "all" || filterOf(d) === app.filter)
    && (app.category === null || d.category === app.category)
    && (!filter || d.name.toLowerCase().includes(filter.toLowerCase()))));
  const running = $derived(list.filter((d) => d.rate > 0));
  const totalRate = $derived(running.reduce((n, d) => n + d.rate, 0));
  const left = $derived(list.filter((d) => d.status !== "complete").reduce((n, d) => n + (d.size - d.completed), 0));

  // The selected download with its source list; refreshed while selected.
  async function loadDetail() {
    if (!selected) return;
    detail = await get<Download>(`/downloads/${selected}`).catch(() => null);
    if (!detail) selected = null;
  }
  $effect(() => { selected; return poll(loadDetail, 2000); });
  $effect(() => { app.tick; loadDetail(); });

  function open(d: Download) {
    if (selected !== d.hash) { selected = d.hash; detail = d; }
  }

  function statusText(d: Download): [string, string] {
    switch (d.status) {
      case "paused": return ["p", t("Paused")];
      case "error": return ["bad", d.error ? t(d.error) : t("Error")];
      case "completing": return ["dl", t("Finishing…")];
      case "complete": return ["done", t("Complete")];
    }
    if (d.rate > 0) return ["dl", t("Downloading")];
    if (d.queued_sources > 0) return ["q", d.queued_sources > 1 ? t("In {n} queues", { n: d.queued_sources }) : t("In 1 queue")];
    return [d.sources ? "q" : "bad", d.sources ? t("Connecting") : t("Looking for sources")];
  }

  const PRIO: Record<Prio, string> = {
    very_low: "Very low", low: "Low", normal: "Normal", high: "High", very_high: "Release", auto: "Auto",
  };

  const PRIO_RANK: Record<Prio, number> = { very_low: 0, low: 1, normal: 2, high: 3, very_high: 4, auto: 2 };
  const STATUS_RANK: Record<string, number> = { dl: 0, q: 1, bad: 2, p: 3, done: 4 };
  const cols = new Columns<Download>("downloads", [
    { id: "name", label: "Name", always: true, sort: byText((d) => d.name) },
    { id: "size", label: "Size", width: 90, num: true, hide: "sm", sort: byNum((d) => d.size), desc: true },
    { id: "done", label: "Downloaded", width: 100, num: true, hide: "sm", off: true, sort: byNum((d) => d.completed), desc: true },
    { id: "progress", label: "Progress", width: 170, hide: "sm", sort: byNum((d) => d.progress), desc: true },
    { id: "speed", label: "Speed", width: 96, num: true, hide: "sm", sort: byNum((d) => d.rate), desc: true },
    { id: "sources", label: "Sources", width: 84, num: true, hide: "sm", sort: byNum((d) => d.active_sources * 1e6 + d.sources), desc: true },
    { id: "priority", label: "Priority", width: 110, hide: "md", sort: byNum((d) => PRIO_RANK[d.priority_now]), desc: true },
    { id: "category", label: "Category", width: 110, hide: "md", off: true, sort: byText((d) => d.category) },
    { id: "status", label: "Status", width: 170, sort: byNum((d) => STATUS_RANK[statusText(d)[0]] * 1e12 - d.rate) },
    { id: "eta", label: "Remaining", width: 96, num: true, hide: "md", sort: byNum((d) => (d.rate > 0 ? d.eta_secs : null) ?? Infinity) },
  ]);
  const upCols = new Columns<Upload>("uploads", [
    { id: "file", label: "File", always: true, sort: byText((u) => u.file_name) },
    { id: "user", label: "User", width: 200, sort: byText((u) => u.nick || u.address) },
    { id: "client", label: "Client", width: 160, hide: "sm", sort: byText((u) => u.software) },
    { id: "sent", label: "Sent", width: 100, num: true, sort: byNum((u) => u.transferred), desc: true },
  ], { id: "sent", dir: -1 });
  const waitCols = new Columns<Upload>("waiting", [
    { id: "file", label: "File", always: true, sort: byText((u) => u.file_name) },
    { id: "user", label: "User", width: 200, sort: byText((u) => u.nick || u.address) },
    { id: "client", label: "Client", width: 160, hide: "sm", sort: byText((u) => u.software) },
    { id: "waiting", label: "Waiting", width: 100, num: true, sort: byNum((u) => u.waiting_secs), desc: true },
    { id: "rank", label: "Rank", width: 72, num: true, sort: byNum((u) => u.rank) },
  ], { id: "rank", dir: 1 });
  const rows = $derived(cols.sorted(list));
  const uc = $derived(app.filter === "uploading" ? upCols : waitCols);

  const action = (d: Download, a: "pause" | "resume") =>
    act(() => post(`/downloads/${d.hash}/${a}`), t(a === "pause" ? "Paused {name}" : "Resumed {name}", { name: d.name }));
  const toggle = (d: Download) => d.status === "downloading" ? action(d, "pause")
    : d.status === "paused" || d.status === "error" ? action(d, "resume") : undefined;

  async function cancel(d: Download) {
    const done = d.status === "complete";
    if (!(await confirmIt(done
      ? { title: t("Remove “{name}” from the list?", { name: d.name }), body: t("The file stays where it is."), ok: t("Remove from list") }
      : { title: t("Cancel “{name}”?", { name: d.name }), body: t("What was downloaded so far will be deleted."), ok: t("Cancel download"), no: t("Keep downloading") }))) return;
    await act(() => del(`/downloads/${d.hash}`), t(done ? "Removed {name} from the list" : "Cancelled {name}", { name: d.name }));
    if (selected === d.hash) { selected = null; detail = null; }
  }

  const desk = (f: () => unknown) => () => Promise.resolve().then(f).catch(fail);
  function rowMenu(e: MouseEvent, d: Download) {
    open(d);
    const done = d.status === "complete";
    const dir = incoming(d);
    const items: MenuItem[] = [];
    if (d.status === "downloading") items.push({ label: t("Pause"), icon: "pause", run: () => action(d, "pause") });
    if (d.status === "paused" || d.status === "error") items.push({ label: t("Resume"), icon: "play", run: () => action(d, "resume") });
    if (local && done && d.path) {
      items.push({ label: t("Open"), icon: "open", run: desk(() => openFile(d.path!)) });
      items.push({ label: t("Show in folder"), icon: "folder", run: desk(() => reveal(d.path!)) });
    } else if (local && dir) items.push({ label: t("Open the destination folder"), icon: "folder", run: desk(() => openPath(dir)) });
    items.push({ label: t("Copy link"), icon: "copy", run: () => copyLink(d.link) });
    if (!done) {
      items.push("-", { header: t("Priority") });
      for (const p of ["auto", "low", "normal", "high"] as const) {
        items.push({ label: p === "auto" ? t("Auto ({p})", { p: t(PRIO[d.priority_now]) }) : t(PRIO[p]), checked: d.priority === p,
          run: () => act(() => put(`/downloads/${d.hash}/priority`, { priority: p }), t("Priority: {p}", { p: t(PRIO[p]) })) });
      }
      items.push("-", { label: t("In order, for preview"), checked: d.preview,
        run: () => act(() => put(`/downloads/${d.hash}/preview`, { preview: !d.preview }), t(d.preview ? "Back to rarest parts first" : "Downloading in order for preview")) });
    }
    items.push("-", done ? { label: t("Remove from list"), icon: "close", run: () => cancel(d) }
      : { label: t("Cancel download"), icon: "trash", danger: true, run: () => cancel(d) });
    openMenu(e, items);
  }

  const copyLink = (link: string) => copy(link).then(() => toast(t("Link copied")), fail);

  const stateLabel: Record<string, string> = {
    idle: t("Waiting"), connecting: t("Connecting"), asking: t("Asking"), queued: t("In queue"),
    downloading: t("Sending to you"), no_needed_parts: t("Has nothing new"), failed: t("Unreachable"),
  };
  // Senders first, then queued sources by rank, then the rest.
  const order: Record<string, number> = { downloading: 0, queued: 1, asking: 2, connecting: 3, idle: 4, no_needed_parts: 5, failed: 6 };

  // ↑/↓ move the selection, P pauses or resumes it, Delete cancels it, Esc closes the details.
  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement).closest("input, textarea, select, dialog") || e.metaKey || e.ctrlKey || e.altKey || uploadsView) return;
      const i = rows.findIndex((d) => d.hash === selected);
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const next = rows[Math.max(0, Math.min(list.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)))];
        if (next) open(next);
      } else if (e.key === "Escape") { selected = null; detail = null; }
      else if (i >= 0 && e.key.toLowerCase() === "p") toggle(rows[i]);
      else if (i >= 0 && (e.key === "Delete" || e.key === "Backspace") && rows[i].status !== "complete") cancel(rows[i]);
    };
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  });
</script>

{#snippet cell(id: string, d: Download)}
  {#if id === "name"}
    {@const [cls, label] = ftype(d.name)}
    <div class="name"><span class="ftype {cls}">{label}</span><span class="t" title={d.name}>{d.name}</span></div>
  {:else if id === "size"}{bytes(d.size)}
  {:else if id === "done"}{bytes(d.completed)}
  {:else if id === "progress"}<div class="meter-cell"><div class="bar" class:off={d.status === "paused"}><i style:width={`${d.progress * 100}%`}></i></div><span class="num">{Math.floor(d.progress * 100)} %</span></div>
  {:else if id === "speed"}{rate(d.rate)}
  {:else if id === "sources"}{d.active_sources}<span class="muted">/{d.sources}</span>
  {:else if id === "priority"}
    <span title={d.priority === "auto" ? t("Auto ({p})", { p: t(PRIO[d.priority_now]) }) : undefined}>{#if d.status !== "complete"}{t(PRIO[d.priority_now])}{#if d.priority === "auto"} <small class="muted">{t("auto")}</small>{/if}{/if}</span>
  {:else if id === "category"}{#if d.category}{d.category}{:else}<span class="muted">–</span>{/if}
  {:else if id === "status"}
    {@const [sc, st] = statusText(d)}
    <span class="status {sc}" title={d.hint ? t(d.hint) : st}>{st}</span>
  {:else if id === "eta"}{d.rate > 0 && d.eta_secs != null ? duration(d.eta_secs) : "–"}{/if}
{/snippet}

<main class="content column">
  <div class="toolbar-head">
    <div class="title">
      <h1>{app.category ? app.category : t(TITLE[app.filter])}</h1>
      {#if !uploadsView}
        <p>
          {#if list.length}
            {t(list.length > 1 ? "{n} downloads, {a} active." : "1 download, {a} active.", { n: list.length, a: running.length })}
            {#if totalRate > 0}{t("Done in {time}.", { time: duration(left / totalRate) })}{/if}
          {:else}{t("Nothing here. Paste a link or search to start.")}{/if}
        </p>
      {/if}
    </div>
    {#if !uploadsView}
      <div class="tools">
        {#if detail && detail.status !== "complete"}
          {@const d = detail}
          {#if d.status === "paused" || d.status === "error"}
            <button class="icon-btn" aria-label={t("Resume")} title={t("Resume")} onclick={() => action(d, "resume")}><Icon name="play" /></button>
          {:else}
            <button class="icon-btn" aria-label={t("Pause")} title={t("Pause")} onclick={() => action(d, "pause")}><Icon name="pause" /></button>
          {/if}
          <button class="icon-btn" aria-label={t("Cancel download")} title={t("Cancel download")} onclick={() => cancel(d)}><Icon name="trash" /></button>
          <span class="sep"></span>
        {/if}
        {#if app.downloads.some((d) => d.status === "paused")}
          <button class="btn small" onclick={() => act(() => post("/downloads/resume-all"), t("All downloads resumed"))}>{t("Resume all")}</button>
        {/if}
        {#if app.filter === "completed" && list.length}
          <button class="btn small" onclick={async () => { if (await confirmIt({ title: t("Remove finished downloads from the list?"), body: t("The files stay where they are."), ok: t("Clear completed") })) act(() => post<{ removed: number }>("/downloads/clear-completed"), (r) => t("Cleared {n}", { n: r.removed })); }}>{t("Clear completed")}</button>
        {/if}
        <label class="filter">
          <Icon name="search" /><span class="sr-only">{t("Filter downloads")}</span>
          <input bind:value={filter} placeholder={t("Filter")} autocomplete="off" />
        </label>
      </div>
    {/if}
  </div>

  {#if !uploadsView}
    {#if list.length === 0}
      <div class="empty grow">
        <h3>{t(app.filter === "completed" ? "Nothing completed yet" : app.downloads.length ? "No downloads here" : "No downloads yet")}</h3>
        <p>{t("Paste an ed2k:// link anywhere, or type a search in the box above.")}</p>
      </div>
    {:else}
      <div class="grid-wrap grow">
        <table class="list" style:min-width="{cols.minWidth}px">
          <ColumnHead {cols} />
          <tbody>
            {#each rows as d (d.hash)}
              <tr class:sel={selected === d.hash} onclick={() => open(d)} ondblclick={() => toggle(d)} oncontextmenu={(e) => rowMenu(e, d)} aria-selected={selected === d.hash}>
                {#each cols.visible as c (c.id)}<td class={cols.cls(c)}>{@render cell(c.id, d)}</td>{/each}
                {#if cols.filler}<td class="filler"></td>{/if}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  {:else}
    {@const ups = app.filter === "uploading" ? app.uploads.active : app.uploads.waiting}
    {#if ups.length === 0}
      <div class="empty grow">
        <h3>{t(app.filter === "uploading" ? "Nobody is downloading from you right now" : "Nobody is waiting")}</h3>
        <p>{t("Others get your shared files from here. Sharing more helps everyone (and earns you credits).")}</p>
      </div>
    {:else}
      <div class="grid-wrap grow">
        <table class="list" style:min-width="{uc.minWidth}px">
          <ColumnHead cols={uc} />
          <tbody>
            {#each uc.sorted(ups) as u (u.address + u.file)}
              <tr>
                {#each uc.visible as c (c.id)}
                  <td class={uc.cls(c)}>
                    {#if c.id === "file"}<div class="name"><span class="t" title={u.file_name}>{u.file_name}</span></div>
                    {:else if c.id === "user"}{#if u.country}<span class="flag" title={u.country}>{flag(u.country)}</span> {/if}{u.nick || u.address}
                    {:else if c.id === "client"}<span class="muted">{u.software}</span>
                    {:else if c.id === "sent"}{bytes(u.transferred)}
                    {:else if c.id === "waiting"}{duration(u.waiting_secs)}
                    {:else if c.id === "rank"}{u.rank}{/if}
                  </td>
                {/each}
                {#if uc.filler}<td class="filler"></td>{/if}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  {/if}

  {#if detail && !uploadsView}
    {@const d = detail}
    {@const known = d.source_list ?? []}
    <section class="inspector" aria-label={t("Download details")}>
      <div class="inspector-bar">
        <div class="seg" role="tablist">
          <button role="tab" aria-selected={tab === "general"} onclick={() => (tab = "general")}>{t("General")}</button>
          <button role="tab" aria-selected={tab === "sources"} onclick={() => (tab = "sources")}>{t("Sources")}<span class="count">{d.sources.toLocaleString(lang)}</span></button>
          <button role="tab" aria-selected={tab === "notes"} onclick={() => (tab = "notes")}>{t("Comments")}</button>
        </div>
        <span class="grow"></span>
        {#if d.status === "downloading"}<button class="btn small" onclick={() => action(d, "pause")}><Icon name="pause" />{t("Pause")}</button>{/if}
        {#if d.status === "paused" || d.status === "error"}<button class="btn small primary" onclick={() => action(d, "resume")}><Icon name="play" />{t("Resume")}</button>{/if}
        <button class="btn small" onclick={() => copyLink(d.link)}><Icon name="copy" />{t("Copy link")}</button>
        {#if d.status !== "complete"}<button class="btn small danger" onclick={() => cancel(d)}><Icon name="trash" />{t("Cancel download")}</button>{/if}
        <button class="icon-btn small" aria-label={t("Close details")} onclick={() => { selected = null; detail = null; }}><Icon name="close" /></button>
      </div>
      <div class="inspector-body">
        {#if tab === "general"}
          <div class="col">
            <h2 title={d.name}>{d.name}</h2>
            {#if d.hint || d.error}<p class="muted hint">{t(d.error ?? d.hint ?? "")}</p>{/if}
            <Trail parts={d.parts} big max={80} />
            <div class="legend">
              <span style="--c:var(--part-done)">{t("Downloaded")}</span>
              <span style="--c:var(--part-active);--b:var(--part-done)">{t("Partly downloaded")}</span>
              <span style="--c:var(--part-none)">{t("Still missing")}</span>
            </div>
          </div>
          <dl class="kv4">
            <dt>{t("Progress")}</dt><dd>{(d.progress * 100).toLocaleString(lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} % · {t("{done} of {size}", { done: bytes(d.completed), size: bytes(d.size) })}</dd>
            <dt>{t("Remaining")}</dt><dd>{bytes(d.size - d.completed)}{#if d.eta_secs != null && d.rate > 0}{" · "}{t("about {time}", { time: duration(d.eta_secs) })}{/if}</dd>
            <dt>{t("Sources")}</dt><dd>{t("{a} sending, {q} queued, {k} known", { a: d.active_sources, q: d.queued_sources, k: d.sources })}</dd>
            <dt>{t("Parts")}</dt><dd>{t("{done} of {total} complete", { done: [...d.parts].filter((c) => c === "#").length, total: d.parts.length })}{#if d.corrupted_parts}{" · "}{t("Corrupt parts downloaded again: {n}", { n: d.corrupted_parts })}{/if}</dd>
            {#if d.status !== "complete"}
              <dt>{t("Priority")}</dt><dd><Priority path={`/downloads/${d.hash}/priority`} value={d.priority} now={d.priority_now} /></dd>
              {#if cats.length}<dt>{t("Category")}</dt><dd>
                <select class="input" style="width:auto" aria-label={t("Category")} value={d.category}
                  onchange={(e) => act(() => put(`/downloads/${d.hash}/category`, { category: e.currentTarget.value }), t("Category changed"))}>
                  <option value="">{t("None")}</option>
                  {#each cats as c (c)}<option value={c}>{c}</option>{/each}
                </select></dd>{/if}
              <dt>{t("Order")}</dt><dd><label title={t("Gets the first and last parts first, then the rest in order, so you can start playing it early.")}><input type="checkbox" checked={d.preview} onchange={(e) => act(() => put(`/downloads/${d.hash}/preview`, { preview: e.currentTarget.checked }), t(e.currentTarget.checked ? "Downloading in order for preview" : "Back to rarest parts first"))} /> {t("In order, for preview")}</label></dd>
            {/if}
            <dt>{t("Hash")}</dt><dd class="mono">{d.hash}</dd>
          </dl>
        {:else if tab === "sources"}
          {#if known.length === 0}
            <p class="muted">{t("No sources known yet.")}</p>
          {:else}
            <table class="list mini">
              <thead><tr><th style="width:34%">{t("Client")}</th><th style="width:30%">{t("Address")}</th><th style="width:22%">{t("State")}</th><th class="num" style="width:14%">{t("Parts")}</th></tr></thead>
              <tbody>
                {#each [...known].sort((a, b) => (order[a.state] ?? 9) - (order[b.state] ?? 9) || a.queue_rank - b.queue_rank).slice(0, 100) as src (src.address)}
                  <tr>
                    <td>{src.software || "–"}</td>
                    <td class="mono">{#if src.country}<span class="flag" title={src.country}>{flag(src.country)}</span> {/if}{src.address}</td>
                    <td class:dl={src.state === "downloading"} class:q={src.state === "queued"}>{stateLabel[src.state] ?? src.state}{src.state === "queued" && src.queue_rank ? ` · #${src.queue_rank}` : ""}</td>
                    <td class="num">{src.available_parts == null ? "–" : `${src.available_parts}/${d.parts.length}`}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
        {:else}
          <div class="col"><Notes hash={d.hash} /></div>
        {/if}
      </div>
    </section>
  {/if}
</main>
