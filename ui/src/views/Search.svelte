<script lang="ts">
  import { onDestroy } from "svelte";
  import { get, post } from "../lib/api";
  import { bytes, ftype } from "../lib/format";
  import { act, app, fail } from "../lib/state.svelte";
  import type { Search, SearchResult } from "../lib/types";

  const TYPES: [string, string][] = [
    ["", "Any type"], ["Video", "Video"], ["Audio", "Audio"], ["Image", "Images"],
    ["Doc", "Documents"], ["Pro", "Programs"], ["Iso", "Disk images"], ["Arc", "Archives"],
  ];
  const NETWORKS: [string, string][] = [["all", "eD2K + Kad"], ["server", "eD2K servers"], ["kad", "Kad"]];

  let text = $state("");
  let type = $state("");
  let network = $state("all");
  let minSize = $state("");
  let showFilters = $state(false);
  let search = $state<Search | null>(null);
  let sort = $state<"sources" | "size" | "name">("sources");
  let hideKnown = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  const results = $derived.by(() => {
    const r = (search?.results ?? []).filter((x) => !hideKnown || !x.known);
    const by: Record<typeof sort, (a: SearchResult, b: SearchResult) => number> = {
      sources: (a, b) => b.sources - a.sources || b.complete_sources - a.complete_sources,
      size: (a, b) => b.size - a.size,
      name: (a, b) => a.name.localeCompare(b.name),
    };
    return r.sort(by[sort]);
  });

  async function refresh(id: number) {
    clearTimeout(timer);
    try {
      search = await get<Search>(`/searches/${id}`);
      if (!text) text = search.text;
      if (search.running) timer = setTimeout(() => refresh(id), 1000);
    } catch (e) { fail(e); }
  }

  async function run(e?: SubmitEvent) {
    e?.preventDefault();
    if (!text.trim()) return;
    const mb = parseFloat(minSize);
    const r = await act(() => post<{ id: number }>("/searches", {
      text: text.trim(), type: type || undefined, network,
      min_size: mb > 0 ? Math.round(mb * 1024 * 1024) : undefined,
    }));
    if (r) refresh(r.id);
  }

  $effect(() => {
    if (app.pendingSearch) {
      text = app.pendingSearch;
      app.pendingSearch = "";
      run();
    }
  });

  // Coming back to the page shows the latest search again.
  if (!app.pendingSearch) {
    get<{ id: number }[]>("/searches").then((l) => { if (l.length && !search) refresh(l[l.length - 1].id); }, () => {});
  }

  onDestroy(() => clearTimeout(timer));

  async function more() {
    if (!search) return;
    await act(() => post(`/searches/${search!.id}/more`));
    refresh(search.id);
  }

  async function download(r: SearchResult) {
    await act(() => post<{ message?: string }>("/downloads", { search_id: search!.id, hash: r.hash }), `Downloading ${r.name}`);
    r.known = true;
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
      <div><h1>Search</h1><p>Searches eD2K servers and Kad at once. Results with more sources download faster.</p></div>
    </div>
    <form class="toolbar" onsubmit={run}>
      <input class="input" style="flex:1;min-width:200px" bind:value={text} placeholder="What are you looking for?" aria-label="Search text" />
      <select class="input" bind:value={type} aria-label="File type">
        {#each TYPES as [v, l] (v)}<option value={v}>{l}</option>{/each}
      </select>
      <button class="btn primary" type="submit" disabled={!text.trim()}>Search</button>
      <button class="btn ghost" type="button" onclick={() => (showFilters = !showFilters)}>{showFilters ? "Fewer options" : "More options"}</button>
    </form>
    {#if showFilters}
      <div class="toolbar">
        <label class="field"><span>Network</span>
          <select class="input" bind:value={network}>{#each NETWORKS as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>
        </label>
        <label class="field"><span>Minimum size (MB)</span><input class="input" type="number" min="0" bind:value={minSize} style="width:140px" /></label>
      </div>
    {/if}

    {#if search}
      <div class="toolbar">
        <span class="muted">
          {search.results.length} result{search.results.length === 1 ? "" : "s"} for “{search.text}”{search.running ? " · still searching…" : ""}
        </span>
        <span style="flex:1"></span>
        <label class="row muted" style="font-size:13px;gap:6px"><input type="checkbox" bind:checked={hideKnown} />Hide files I have</label>
        <select class="input" bind:value={sort} aria-label="Sort by">
          <option value="sources">Most sources</option><option value="size">Largest</option><option value="name">Name</option>
        </select>
        {#if search.more}<button class="btn" onclick={more}>More results</button>{/if}
      </div>
      {#if results.length === 0}
        <div class="table empty">
          {#if search.running}<h3>Searching…</h3><p>Results appear as servers and Kad nodes answer.</p>
          {:else}<h3>No results</h3><p>Try fewer or different words, or another file type.</p>{/if}
        </div>
      {:else}
        <div class="table"><table>
          <thead><tr><th>Name</th><th class="num">Size</th><th class="num">Sources</th><th></th></tr></thead>
          <tbody>
            {#each results as r (r.hash)}
              {@const [cls, label] = ftype(r.name)}
              <tr>
                <td><div class="name"><span class="ftype {cls}">{label}</span><div>
                  <div class="t" title={r.name}>{r.name}</div>
                  {#if meta(r)}<div class="sub">{meta(r)}</div>{/if}
                </div></div></td>
                <td class="num">{bytes(r.size)}</td>
                <td class="num">{r.sources}{#if r.complete_sources}<span class="muted"> · {r.complete_sources} full</span>{/if}</td>
                <td class="num">
                  {#if r.known}<span class="muted">Already have it</span>
                  {:else}<button class="btn small primary" onclick={() => download(r)}>Download</button>{/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table></div>
      {/if}
    {:else}
      <div class="table empty"><h3>Find files on eD2K and Kad</h3><p>Type a few words and press Enter. You can also type in the box at the top from any page.</p></div>
    {/if}
  </section>
</main>
