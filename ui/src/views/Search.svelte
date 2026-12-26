<script lang="ts">
  import { onDestroy, tick, untrack } from "svelte";
  import { ApiError, del, get, post } from "../lib/api";
  import { Selection } from "../lib/selection";
  import { Rows } from "../lib/virtual.svelte";
  import { confirmIt } from "../lib/ask.svelte";
  import { bytes, ftype } from "../lib/format";
  import { act, app, fail, go, refreshLists, validated } from "../lib/state.svelte";
  import Icon from "../lib/Icon.svelte";
  import ColumnHead from "../lib/ColumnHead.svelte";
  import { byNum, byText, Columns } from "../lib/columns.svelte";
  import { openMenu } from "../lib/menu.svelte";
  import { copy } from "../lib/format";
  import { toast } from "../lib/state.svelte";
  import type { SavedSearch, SavedSearchView, Search, SearchResult, SearchSummary, TrustReason } from "../lib/types";
  import { lang, t } from "../lib/i18n";

  const TYPES: [string, string][] = [
    ["", t("Any type")], ["Video", t("Video")], ["Audio", t("Audio")], ["Image", t("Images")],
    ["Doc", t("Documents")], ["Pro", t("Programs")], ["Iso", t("Disk images")], ["Arc", t("Archives")],
  ];
  const NETWORKS: [string, string][] = [["all", "eD2K + Kad"], ["server", t("eD2K servers")], ["kad", "Kad"]];

  let text = $state("");
  let type = $state("");
  let network = $state("all");
  let minSize = $state("");
  let maxSize = $state("");
  let unit = $state<"MB" | "GB">("MB");
  let extension = $state("");
  let minSources = $state("");
  let showFilters = $state(false);
  let search = $state<Search | null>(null);
  let hideKnown = $state(false);
  let hideFakes = $state(true);
  let saved = $state<SavedSearchView[]>([]);
  /** What the shown search asked for, to save it as is. */
  let asked = $state<SavedSearch | null>(null);
  let onlyComplete = $state(false);
  let within = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** What each tab's search asked for, to save it as is or spot it run again. */
  const askedOf = new Map<number, SavedSearch>();
  /** Searches started here, one tab each; saved searches have their own row. */
  let tabs = $state<SearchSummary[]>([]);
  /** Oldest tabs close past this, so finished searches don't pile up in memory. */
  const MAX_TABS = 12;
  let showing = -1;

  const cols = new Columns<SearchResult>("search", [
    { id: "name", label: "Name", always: true, sort: byText((r) => r.name) },
    { id: "type", label: "Type", width: 100, hide: "sm", off: true, sort: byText((r) => r.file_type) },
    { id: "size", label: "Size", width: 100, num: true, sort: byNum((r) => r.size), desc: true },
    { id: "sources", label: "Sources", width: 120, num: true, sort: (a, b) => a.sources - b.sources || a.complete_sources - b.complete_sources, desc: true },
    { id: "action", label: "", width: 150, num: true, always: true },
  ], { id: "sources", dir: -1 });

  const results = $derived.by(() => {
    const words = within.toLowerCase().split(/\s+/).filter(Boolean);
    return cols.sorted((search?.results ?? []).filter((x) => (!hideKnown || !x.known) && (!onlyComplete || x.complete_sources > 0)
      && (!hideFakes || x.trust !== "fake")
      && words.every((w) => x.name.toLowerCase().includes(w))));
  });
  const win = new Rows();
  const w = $derived(win.range(results.length));

  async function refresh(id: number) {
    clearTimeout(timer);
    if (showing !== id) { showing = id; within = ""; asked = askedOf.get(id) ?? null; sel.clear(); }
    try {
      const s = await get<Search>(`/searches/${id}`);
      if (showing !== id) return; // another tab was picked meanwhile
      search = s;
      // A user's files are nothing to search again or save.
      if (!s.user) {
        if (!asked) asked = s.asked;
        if (tabs.some((x) => x.id === id)) askedOf.set(id, s.asked);
        if (!text) text = s.text;
      }
      const tab = tabs.find((x) => x.id === id);
      if (tab) tab.results = s.results.length;
      if (s.running) timer = setTimeout(function again() {
        // A hidden window waits; the count on the tab still follows the events.
        if (document.hidden) timer = setTimeout(again, 1000);
        else refresh(id);
      }, 1000);
    } catch (e) { if (showing === id) fail(e); }
  }

  /** Ids closed here: a sync that read the list before the server dropped them must
   * not bring them back. */
  const closed = new Set<number>();

  /** `remote`: another window closed it, so the server already has. */
  function closeTab(id: number, remote = false) {
    const i = tabs.findIndex((x) => x.id === id);
    if (i < 0) return;
    tabs.splice(i, 1);
    askedOf.delete(id);
    if (!remote) { closed.add(id); del(`/searches/${id}`).catch(() => {}); }
    if (search?.id !== id) return;
    clearTimeout(timer);
    const next = tabs[Math.min(i, tabs.length - 1)];
    if (next) refresh(next.id);
    else { search = null; asked = null; showing = -1; }
  }

  function closeAll() {
    search = null; // so that closing one doesn't load the next
    clearTimeout(timer);
    for (const x of [...tabs]) closeTab(x.id);
    asked = null; showing = -1;
  }

  function tabKeys(e: KeyboardEvent, i: number) {
    const to = e.key === "ArrowRight" ? i + 1 : e.key === "ArrowLeft" ? i - 1 : -2;
    if (e.key === "Delete") closeTab(tabs[i].id);
    else if (tabs[to]) { refresh(tabs[to].id); (e.currentTarget as HTMLElement).parentElement?.querySelectorAll<HTMLElement>("[role=tab]")[to]?.focus(); }
  }

  async function run(e?: SubmitEvent) {
    e?.preventDefault();
    if (!text.trim()) return;
    const size = (v: string) => { const n = parseFloat(v.replace(",", ".")); return n > 0 ? Math.round(n * 1024 ** (unit === "GB" ? 3 : 2)) : undefined; };
    const srcs = parseInt(minSources);
    const q: SavedSearch = {
      text: text.trim(), type: type || undefined, network,
      min_size: size(minSize), max_size: size(maxSize),
      extension: extension.trim().replace(/^\./, "").toLowerCase() || undefined,
      every_hours: 6,
    };
    const r = await act(() => post<{ id: number }>("/searches", { ...q, min_sources: srcs > 0 ? srcs : undefined }));
    if (r) {
      askedOf.set(r.id, q);
      // A sync may have added it already, from the event the search sent.
      const tab = tabs.find((x) => x.id === r.id) ?? { id: r.id, text: q.text, results: 0 };
      tabs = tabs.filter((x) => x.id !== r.id);
      // The same search again replaces its tab with fresh results.
      const old = tabs.findIndex((x) => { const a = askedOf.get(x.id); return a ? sameSearch(a, q) : x.text.toLowerCase() === q.text.toLowerCase(); });
      if (old >= 0) {
        const gone = tabs[old].id;
        tabs[old] = tab;
        askedOf.delete(gone);
        closed.add(gone);
        del(`/searches/${gone}`).catch(() => {});
      } else tabs.push(tab);
      while (tabs.length > MAX_TABS) closeTab(tabs[0].id);
      refresh(r.id);
    }
  }

  $effect(() => {
    if (app.pendingSearch) {
      text = app.pendingSearch;
      app.pendingSearch = "";
      run();
    }
  });

  $effect(() => {
    if (app.openSearch !== null) { const id = app.openSearch; app.openSearch = null; untrack(() => refresh(id)); }
  });

  // Tabs follow the server's searches, so every window shows the same ones: on coming
  // back to the page, and whenever events arrive (a search opened or closed elsewhere,
  // a saved search's run finished).
  let syncing = false;
  let again = false;
  async function sync() {
    if (syncing) { again = true; return; }
    syncing = true;
    // Tabs opened while the list is read are newer than it.
    const before = new Set(tabs.map((x) => x.id));
    try {
      const [l, sv] = await Promise.all([get<SearchSummary[]>("/searches"), get<SavedSearchView[]>("/saved-searches")]);
      saved = sv;
      const runs = new Set(sv.map((x) => x.search_id));
      const live = new Map(l.map((x) => [x.id, x]));
      for (const x of tabs.filter((x) => before.has(x.id) && !live.has(x.id))) closeTab(x.id, true);
      for (const x of tabs) x.results = live.get(x.id)?.results ?? x.results;
      const have = new Set(tabs.map((x) => x.id));
      tabs.push(...l.filter((x) => !runs.has(x.id) && !have.has(x.id) && !closed.has(x.id)));
      if (tabs.length && !search) refresh(tabs[tabs.length - 1].id);
    } catch { /* the next event tries again */ }
    syncing = false;
    if (again) { again = false; sync(); }
  }
  $effect(() => { void app.searches; untrack(sync); });
  // The shown tab stays in sight when the row scrolls (narrow windows, many tabs).
  let tabRow = $state<HTMLElement>();
  $effect(() => {
    void search?.id; void tabs.length;
    tick().then(() => {
      const on = tabRow?.querySelector(".search-tab.on");
      if (!tabRow || !on) return;
      // Sideways only: scrollIntoView would also move the page away from the results.
      const row = tabRow.getBoundingClientRect(), tab = on.getBoundingClientRect();
      if (tab.left < row.left) tabRow.scrollLeft -= row.left - tab.left;
      else if (tab.right > row.right) tabRow.scrollLeft += tab.right - row.right;
    });
  });
  // Counts come with the events; no request needed.
  $effect(() => {
    const p = app.searchProgress;
    untrack(() => { const tab = p && tabs.find((x) => x.id === p.id); if (tab) tab.results = p.results; });
  });

  onDestroy(() => clearTimeout(timer));

  const sameSearch = (a: SavedSearch, b: SavedSearch) => a.text.trim().toLowerCase() === b.text.trim().toLowerCase()
    && (a.type ?? "") === (b.type ?? "") && a.network === b.network && (a.min_size ?? null) === (b.min_size ?? null)
    && (a.max_size ?? null) === (b.max_size ?? null) && (a.extension ?? "") === (b.extension ?? "");
  const isSaved = $derived(!!asked && saved.some((x) => sameSearch(x, asked!)));

  async function saveSearch() {
    if (!asked) return;
    const r = await act(() => post<SavedSearchView[]>("/saved-searches", asked), t("Saved: openmule repeats this search every 6 hours and tells you about new files"));
    if (r) saved = r;
  }
  async function forget(i: number) {
    const r = await act(() => del<SavedSearchView[]>(`/saved-searches/${i}`));
    if (r) saved = r;
  }
  function openSaved(x: SavedSearchView) {
    if (x.search_id) { askedOf.set(x.search_id, x); text = x.text; refresh(x.search_id); }
    else { text = x.text; type = x.type ?? ""; network = x.network; run(); }
  }

  const REASONS: Record<TrustReason, string> = {
    disguised_program: "A program disguised as another kind of file",
    risky_type: "A kind of file that is rarely shared for good reasons",
    too_small: "Too small for this kind of file",
    many_names: "Shared under several unrelated names",
    rated_fake: "People who have it rated it as fake",
  };
  const why = (r: SearchResult) => r.trust_reasons.map((x) => t(REASONS[x])).join(" · ");

  async function more() {
    if (!search) return;
    await act(() => post(`/searches/${search!.id}/more`));
    refresh(search.id);
  }

  async function download(r: SearchResult) {
    if (r.trust !== "ok" && !(await confirmIt({
      title: t(r.trust === "fake" ? "This looks like a fake" : "This file looks suspicious"),
      body: why(r), ok: t("Download anyway"),
    }))) return;
    await act(() => validated((force) => post<{ message?: string }>("/downloads", { search_id: search!.id, hash: r.hash, force })), t("Downloading {name}", { name: r.name }));
    r.known = true;
  }

  // Results picked to download together; those already had can't be picked.
  const sel = new Selection();
  const hashes = $derived(results.map((r) => r.hash));
  const picked = $derived(sel.picked(results, (r) => r.hash).filter((r) => !r.known));

  async function downloadMany(rs: SearchResult[]) {
    const odd = rs.filter((r) => r.trust !== "ok").length;
    if (odd && !(await confirmIt({
      title: odd === 1 ? t("1 of these files looks suspicious") : t("{n} of these files look suspicious", { n: odd }),
      body: t("Download all {n} anyway?", { n: rs.length }), ok: t("Download anyway"),
    }))) return;
    const id = search!.id;
    const send = (list: SearchResult[], force: boolean) =>
      Promise.allSettled(list.map((r) => post("/downloads", { search_id: id, hash: r.hash, force })));
    let res = await send(rs, false);
    // Downloaded before (the validator's 409): asked once for all of them.
    const before = rs.filter((_, i) => { const x = res[i]; return x.status === "rejected" && x.reason instanceof ApiError && x.reason.status === 409; });
    const started = rs.filter((_, i) => res[i].status === "fulfilled");
    let failed = res.filter((x): x is PromiseRejectedResult => x.status === "rejected" && !(x.reason instanceof ApiError && x.reason.status === 409));
    if (before.length && (await confirmIt({
      title: before.length === 1 ? t("1 of them was downloaded before") : t("{n} of them were downloaded before", { n: before.length }),
      body: t("Download them again anyway?"), ok: t("Download"),
    }))) {
      res = await send(before, true);
      started.push(...before.filter((_, i) => res[i].status === "fulfilled"));
      failed = failed.concat(res.filter((x): x is PromiseRejectedResult => x.status === "rejected"));
    }
    for (const r of started) r.known = true;
    if (started.length) toast(started.length === 1 ? t("Downloading {name}", { name: started[0].name }) : t("Downloading {n} files", { n: started.length }));
    if (failed.length) fail(failed[0].reason);
    sel.clear();
    app.tick++;
    refreshLists();
  }

  const link = (r: SearchResult) => `ed2k://|file|${encodeURIComponent(r.name)}|${r.size}|${r.hash}|/`;
  const known = (r: SearchResult) => app.downloads.find((d) => d.hash.toLowerCase() === r.hash.toLowerCase());
  function showKnown(r: SearchResult) {
    const dl = known(r);
    if (dl) { app.filter = "all"; app.category = null; }
    go(dl ? "transfers" : "library");
  }
  const filtersOn = $derived([minSize, maxSize, extension, minSources].some((v) => v.trim()) || network !== "all");

  function rowMenu(e: MouseEvent, r: SearchResult) {
    if (!sel.keys.has(r.hash) && picked.length) sel.clear();
    if (picked.length > 1) {
      const rs = picked;
      return openMenu(e, [
        { label: t("Download {n} files", { n: rs.length }), icon: "down", run: () => downloadMany(rs) },
        { label: t("Copy links"), icon: "copy", run: () => copy(rs.map(link).join("\n")).then(() => toast(t("Links copied")), fail) },
      ]);
    }
    openMenu(e, [
      r.known ? { label: t(known(r) ? "Show it in Transfers" : "Show it in the Library"), icon: "check", run: () => showKnown(r) }
        : { label: t("Download"), icon: "down", run: () => download(r) },
      { label: t("Copy link"), icon: "copy", run: () => copy(link(r)).then(() => toast(t("Link copied")), fail) },
    ]);
  }

  function meta(r: SearchResult): string {
    const bits = [r.artist, r.album, r.codec, r.bitrate ? `${r.bitrate} kbps` : null,
      r.length ? `${Math.floor(r.length / 60)}:${String(r.length % 60).padStart(2, "0")}` : null];
    return bits.filter(Boolean).join(" · ");
  }
</script>

<main class="content">
  <section class="pane">
    <div class="pagehead">
      <div><h1>{t("Search")}</h1><p>{t("Searches eD2K servers and Kad at once. Results with more sources download faster.")}</p></div>
    </div>
    <form class="toolbar" onsubmit={run}>
      <input class="input" style="flex:1;min-width:200px" bind:value={text} placeholder={t("What are you looking for?")} aria-label={t("Search text")} />
      <select class="input" bind:value={type} aria-label={t("File type")}>
        {#each TYPES as [v, l] (v)}<option value={v}>{l}</option>{/each}
      </select>
      <button class="btn primary" type="submit" disabled={!text.trim()}>{t("Search")}</button>
      <button class="btn ghost" type="button" aria-expanded={showFilters} onclick={() => (showFilters = !showFilters)}>{t(showFilters ? "Fewer options" : "More options")}{#if filtersOn && !showFilters}<span class="count">•</span>{/if}</button>
    </form>
    {#if showFilters}
      <div class="toolbar filters">
        <label class="field"><span>{t("Network")}</span>
          <select class="input" bind:value={network}>{#each NETWORKS as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>
        </label>
        <div class="field"><span id="size-l">{t("Size")}</span>
          <div class="row" role="group" aria-labelledby="size-l" style="gap:6px;flex-wrap:nowrap">
            <input class="input" type="number" min="0" step="any" bind:value={minSize} placeholder={t("min.")} aria-label={t("Minimum size")} style="width:90px" />
            <span class="muted">–</span>
            <input class="input" type="number" min="0" step="any" bind:value={maxSize} placeholder={t("max.")} aria-label={t("Maximum size")} style="width:90px" />
            <select class="input" bind:value={unit} aria-label={t("Size unit")} style="width:auto"><option>MB</option><option>GB</option></select>
          </div>
        </div>
        <label class="field"><span>{t("Extension")}</span><input class="input" bind:value={extension} placeholder="mkv, iso, flac…" style="width:130px" autocomplete="off" /></label>
        <label class="field"><span>{t("At least this many sources")}</span><input class="input" type="number" min="0" bind:value={minSources} style="width:110px" /></label>
        {#if filtersOn}<button class="btn ghost" type="button" style="align-self:end" onclick={() => { minSize = maxSize = extension = minSources = ""; network = "all"; }}>{t("Clear filters")}</button>{/if}
      </div>
    {/if}

    {#if saved.length}
      <div class="toolbar saved" aria-label={t("Saved searches")}>
        <span class="muted">{t("Saved searches")}</span>
        <div class="chips">
          {#each saved as x, i (x.text + i)}
            <span class="chip" class:on={search?.id === x.search_id && !!x.search_id}>
              <button class="link" onclick={() => openSaved(x)} title={t("Every {n} h", { n: x.every_hours })}>{x.text}{#if x.new}<span class="count">{x.new}</span>{/if}</button>
              <button class="link" aria-label={t("Forget {name}", { name: x.text })} onclick={() => forget(i)}>×</button>
            </span>
          {/each}
        </div>
      </div>
    {/if}
    {#if tabs.length}
      <div class="tabs search-tabs" bind:this={tabRow} role="tablist" aria-label={t("Searches")}>
        {#each tabs as x, i (x.id)}
          <span class="search-tab" class:on={search?.id === x.id}>
            <button role="tab" aria-selected={search?.id === x.id} tabindex={search?.id === x.id ? 0 : -1}
              onclick={() => refresh(x.id)} onkeydown={(e) => tabKeys(e, i)} title={x.text}
              onauxclick={(e) => { if (e.button === 1) closeTab(x.id); }}>{x.text}<span class="n">{x.results.toLocaleString(lang)}</span></button>
            <button class="close" aria-label={t("Close {name}", { name: x.text })} onclick={() => closeTab(x.id)}>×</button>
          </span>
        {/each}
        {#if tabs.length > 1}<button class="btn small ghost" style="align-self:center;flex:none" onclick={closeAll}>{t("Close all searches")}</button>{/if}
      </div>
    {/if}
    {#if search}
      <div class="toolbar">
        <span class="muted">
          {search.user ? t("{n} files shared by {name}", { n: search.results.length.toLocaleString(lang), name: search.text }) : t(search.results.length === 1 ? "1 result for “{text}”" : "{n} results for “{text}”", { n: search.results.length.toLocaleString(lang), text: search.text })}{#if results.length !== search.results.length}{" · "}{t("{n} shown", { n: results.length.toLocaleString(lang) })}{/if}{search.running ? ` · ${t(search.user ? "waiting for their answer…" : "still searching…")}` : ""}
        </span>
        <span style="flex:1"></span>
        <label class="filter">
          <Icon name="search" /><span class="sr-only">{t("Filter results")}</span>
          <input bind:value={within} placeholder={t("Filter results")} autocomplete="off" />
        </label>
        <label class="row muted" style="font-size:13px;gap:6px"><input type="checkbox" bind:checked={onlyComplete} />{t("Only with complete sources")}</label>
        <label class="row muted" style="font-size:13px;gap:6px"><input type="checkbox" bind:checked={hideKnown} />{t("Hide files I have")}</label>
        <label class="row muted" style="font-size:13px;gap:6px"><input type="checkbox" bind:checked={hideFakes} />{t("Hide likely fakes")}</label>
        {#if asked && !isSaved}<button class="btn" onclick={saveSearch} title={t("Repeat this search every 6 hours and get told about new files")}>{t("Save search")}</button>{/if}
        {#if picked.length}
          <button class="btn primary" onclick={() => downloadMany(picked)}><Icon name="down" />{picked.length === 1 ? t("Download 1 file") : t("Download {n} files", { n: picked.length })}</button>
          <button class="icon-btn" aria-label={t("Clear selection")} title={t("Clear selection")} onclick={() => sel.clear()}><Icon name="close" /></button>
        {/if}
        {#if search.more}<button class="btn" onclick={more}>{t("More results")}</button>{/if}
      </div>
      {#if results.length === 0}
        <div class="table empty">
          {#if search.user && !search.results.length}<h3>{t(search.running ? "Asking for their files…" : "No files to show")}</h3><p>{t("They may not share their list: most people keep it private.")}</p>
          {:else if search.running}<h3>{t("Searching…")}</h3><p>{t("Results appear as servers and Kad nodes answer.")}</p>
          {:else if search.results.length}<h3>{t("Nothing matches the filters")}</h3><p>{t("Clear the filter box or the checkboxes above to see all results.")}</p>
          {:else}<h3>{t("No results")}</h3><p>{t("Try fewer or different words, or another file type.")}</p>{/if}
        </div>
      {:else}
        <div class="table"><table class="list" style:min-width="{cols.minWidth + 36}px">
          <ColumnHead {cols} pick={{ all: picked.length > 0 && picked.length === results.filter((r) => !r.known).length, some: picked.length > 0,
            set: (on) => sel.all(on ? results.filter((r) => !r.known).map((r) => r.hash) : [], on) }} />
          <tbody {@attach win.attach}>
            {#if w.before}<tr class="spacer" aria-hidden="true"><td style:height="{w.before}px"></td></tr>{/if}
            {#each results.slice(w.start, w.end) as r (r.hash)}
              {@const on = !r.known && sel.keys.has(r.hash)}
              <tr class:sel={on} aria-selected={on} oncontextmenu={(e) => rowMenu(e, r)} ondblclick={() => (r.known ? showKnown(r) : download(r))}
                onmousedown={(e) => { if (e.shiftKey) e.preventDefault(); }}
                onclick={(e) => { if (!r.known && !(e.target as HTMLElement).closest("button, a, input")) sel.click(e, r.hash, hashes); }}>
                <td class="rowpick"><input type="checkbox" checked={on} disabled={r.known} aria-label={t("Select {name}", { name: r.name })}
                  onclick={(e) => { if (e.shiftKey) { e.preventDefault(); sel.click({ shiftKey: true, ctrlKey: true }, r.hash, hashes); } else sel.toggle(r.hash); }} /></td>
                {#each cols.visible as c (c.id)}
                  <td class={cols.cls(c)}>
                    {#if c.id === "name"}
                      {@const [cls, label] = ftype(r.name)}
                      <div class="name"><span class="ftype {cls}">{label}</span><div>
                        <div class="t" title={r.name}>{#if r.new}<span class="new-tag">{t("New")}</span>{/if}{r.name}</div>
                        {#if r.trust !== "ok"}<div class="trust {r.trust}" title={why(r)}><Icon name="alert" />{t(r.trust === "fake" ? "Likely fake" : "Suspicious")}: {why(r)}</div>{/if}
                        {#if meta(r)}<div class="sub">{meta(r)}</div>{/if}
                      </div></div>
                    {:else if c.id === "type"}{r.file_type ? t(TYPES.find(([v]) => v.toLowerCase() === r.file_type.toLowerCase())?.[1] ?? r.file_type) : "–"}
                    {:else if c.id === "size"}{bytes(r.size)}
                    {:else if c.id === "sources"}<div class="stack"><span>{r.sources.toLocaleString(lang)}</span>{#if r.complete_sources}<small>{r.complete_sources === 1 ? t("1 complete") : t("{n} complete", { n: r.complete_sources.toLocaleString(lang) })}</small>{/if}</div>
                    {:else if c.id === "action"}
                      {#if r.known}
                        {@const dl = known(r)}
                        <button class="btn small ghost have" title={t(dl ? "Show it in Transfers" : "Show it in the Library")} onclick={() => showKnown(r)}>
                          <Icon name="check" />{t(dl ? (dl.status === "complete" ? "Downloaded" : "Downloading") : "In your library")}</button>
                      {:else}<button class="btn small primary" onclick={() => download(r)}>{t("Download")}</button>{/if}
                    {/if}
                  </td>
                {/each}
                {#if cols.filler}<td class="filler"></td>{/if}
              </tr>
            {/each}
            {#if w.after}<tr class="spacer" aria-hidden="true"><td style:height="{w.after}px"></td></tr>{/if}
          </tbody>
        </table></div>
      {/if}
    {:else}
      <div class="table empty"><h3>{t("Find files on eD2K and Kad")}</h3><p>{t("Type a few words and press Enter. You can also type in the box at the top from any page.")}</p></div>
    {/if}
  </section>
</main>
