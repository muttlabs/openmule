<script lang="ts">
  import { onMount } from "svelte";
  import { lang, t } from "../lib/i18n";
  import { del, get, post, put } from "../lib/api";
  import { bytes, copy, duration, ftype, rate } from "../lib/format";
  import { act, app, fail, filterOf, poll, toast, type Filter } from "../lib/state.svelte";
  import Trail from "../lib/Trail.svelte";
  import Icon from "../lib/Icon.svelte";
  import Notes from "../lib/Notes.svelte";
  import Priority from "../lib/Priority.svelte";
  import type { Config, Download, Priority as Prio } from "../lib/types";

  let selected = $state<string | null>(null);
  let detail = $state<Download | null>(null);
  let tab = $state<"general" | "sources" | "notes">("general");
  let filter = $state("");

  let cats = $state<string[]>([]);
  get<Config>("/config").then((c) => (cats = c.categories.map((x) => x.name)), () => {});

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

  const action = (d: Download, a: "pause" | "resume") =>
    act(() => post(`/downloads/${d.hash}/${a}`), t(a === "pause" ? "Paused {name}" : "Resumed {name}", { name: d.name }));
  const toggle = (d: Download) => d.status === "downloading" ? action(d, "pause")
    : d.status === "paused" || d.status === "error" ? action(d, "resume") : undefined;

  async function cancel(d: Download) {
    if (!confirm(t("Cancel “{name}” and delete what was downloaded?", { name: d.name }))) return;
    await act(() => del(`/downloads/${d.hash}`), t("Cancelled {name}", { name: d.name }));
    selected = null;
    detail = null;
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
      if ((e.target as HTMLElement).closest("input, textarea, select") || e.metaKey || e.ctrlKey || e.altKey || uploadsView) return;
      const i = list.findIndex((d) => d.hash === selected);
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const next = list[Math.max(0, Math.min(list.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)))];
        if (next) open(next);
      } else if (e.key === "Escape") { selected = null; detail = null; }
      else if (i >= 0 && e.key.toLowerCase() === "p") toggle(list[i]);
      else if (i >= 0 && (e.key === "Delete" || e.key === "Backspace") && list[i].status !== "complete") cancel(list[i]);
    };
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  });
</script>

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
          <button class="btn small" onclick={() => act(() => post<{ removed: number }>("/downloads/clear-completed"), (r) => t("Cleared {n}", { n: r.removed }))}>{t("Clear completed")}</button>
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
        <table class="list">
          <thead><tr>
            <th style="width:30%">{t("Name")}</th><th class="num hide-sm" style="width:8%">{t("Size")}</th>
            <th class="hide-sm" style="width:15%">{t("Progress")}</th><th class="num hide-sm" style="width:8%">{t("Speed")}</th>
            <th class="num hide-sm" style="width:7%">{t("Sources")}</th><th class="hide-md" style="width:9%">{t("Priority")}</th>
            <th class="st" style="width:15%">{t("Status")}</th><th class="num hide-md" style="width:8%">{t("Remaining")}</th>
          </tr></thead>
          <tbody>
            {#each list as d (d.hash)}
              {@const [cls, label] = ftype(d.name)}
              {@const [sc, st] = statusText(d)}
              <tr class:sel={selected === d.hash} onclick={() => open(d)} ondblclick={() => toggle(d)} aria-selected={selected === d.hash}>
                <td><div class="name"><span class="ftype {cls}">{label}</span><span class="t" title={d.name}>{d.name}</span></div></td>
                <td class="num hide-sm">{bytes(d.size)}</td>
                <td class="hide-sm"><div class="meter-cell"><div class="bar" class:off={d.status === "paused"}><i style:width={`${d.progress * 100}%`}></i></div><span class="num">{Math.floor(d.progress * 100)} %</span></div></td>
                <td class="num hide-sm">{rate(d.rate)}</td>
                <td class="num hide-sm">{d.active_sources}<span class="muted">/{d.sources}</span></td>
                <td class="hide-md" title={d.priority === "auto" ? t("Auto ({p})", { p: t(PRIO[d.priority_now]) }) : undefined}>{#if d.status !== "complete"}{t(PRIO[d.priority_now])}{#if d.priority === "auto"} <small class="muted">{t("auto")}</small>{/if}{/if}</td>
                <td><span class="status {sc}" title={d.hint ? t(d.hint) : st}>{st}</span></td>
                <td class="num hide-md">{d.rate > 0 && d.eta_secs != null ? duration(d.eta_secs) : "–"}</td>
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
        <table class="list">
          <thead><tr><th style="width:40%">{t("File")}</th><th style="width:24%">{t("User")}</th><th class="hide-sm" style="width:18%">{t("Client")}</th><th class="num" style="width:10%">{t(app.filter === "uploading" ? "Sent" : "Waiting")}</th>{#if app.filter === "waiting"}<th class="num" style="width:8%">{t("Rank")}</th>{/if}</tr></thead>
          <tbody>
            {#each ups as u (u.address + u.file)}
              <tr>
                <td><div class="name"><span class="t" title={u.file_name}>{u.file_name}</span></div></td>
                <td>{u.nick || u.address}</td>
                <td class="hide-sm muted">{u.software}</td>
                <td class="num">{app.filter === "uploading" ? bytes(u.transferred) : duration(u.waiting_secs)}</td>
                {#if app.filter === "waiting"}<td class="num">{u.rank}</td>{/if}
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
          <button role="tab" aria-selected={tab === "sources"} onclick={() => (tab = "sources")}>{t("Sources")} <span class="muted">{d.sources}</span></button>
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
              <span style="--c:var(--part-active)">{t("Partly downloaded")}</span>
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
                    <td class="mono">{src.address}</td>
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
