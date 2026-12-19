<script lang="ts">
  import { onDestroy } from "svelte";
  import { get, post } from "../lib/api";
  import { bytes, ftype } from "../lib/format";
  import { act, app, fail, go } from "../lib/state.svelte";
  import Icon from "../lib/Icon.svelte";
  import type { Search, SearchResult } from "../lib/types";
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
    await act(() => post<{ message?: string }>("/downloads", { search_id: search!.id, hash: r.hash }), t("Downloading {name}", { name: r.name }));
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
      <div><h1>{t("Search")}</h1><p>{t("Searches eD2K servers and Kad at once. Results with more sources download faster.")}</p></div>
    </div>
    <form class="toolbar" onsubmit={run}>
      <input class="input" style="flex:1;min-width:200px" bind:value={text} placeholder={t("What are you looking for?")} aria-label={t("Search text")} />
      <select class="input" bind:value={type} aria-label={t("File type")}>
        {#each TYPES as [v, l] (v)}<option value={v}>{l}</option>{/each}
      </select>
      <button class="btn primary" type="submit" disabled={!text.trim()}>{t("Search")}</button>
      <button class="btn ghost" type="button" onclick={() => (showFilters = !showFilters)}>{t(showFilters ? "Fewer options" : "More options")}</button>
    </form>
    {#if showFilters}
      <div class="toolbar">
        <label class="field"><span>{t("Network")}</span>
          <select class="input" bind:value={network}>{#each NETWORKS as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>
        </label>
        <label class="field"><span>{t("Minimum size (MB)")}</span><input class="input" type="number" min="0" bind:value={minSize} style="width:140px" /></label>
      </div>
    {/if}

    {#if search}
      <div class="toolbar">
        <span class="muted">
          {t(search.results.length === 1 ? "1 result for “{text}”" : "{n} results for “{text}”", { n: search.results.length, text: search.text })}{search.running ? ` · ${t("still searching…")}` : ""}
        </span>
        <span style="flex:1"></span>
        <label class="row muted" style="font-size:13px;gap:6px"><input type="checkbox" bind:checked={hideKnown} />{t("Hide files I have")}</label>
        <select class="input" bind:value={sort} aria-label={t("Sort by")}>
          <option value="sources">{t("Most sources")}</option><option value="size">{t("Largest")}</option><option value="name">{t("Name")}</option>
        </select>
        {#if search.more}<button class="btn" onclick={more}>{t("More results")}</button>{/if}
      </div>
      {#if results.length === 0}
        <div class="table empty">
          {#if search.running}<h3>{t("Searching…")}</h3><p>{t("Results appear as servers and Kad nodes answer.")}</p>
          {:else}<h3>{t("No results")}</h3><p>{t("Try fewer or different words, or another file type.")}</p>{/if}
        </div>
      {:else}
        <div class="table"><table>
          <thead><tr><th>{t("Name")}</th><th class="num">{t("Size")}</th><th class="num">{t("Sources")}</th><th></th></tr></thead>
          <tbody>
            {#each results as r (r.hash)}
              {@const [cls, label] = ftype(r.name)}
              <tr>
                <td class="fill"><div class="name"><span class="ftype {cls}">{label}</span><div>
                  <div class="t" title={r.name}>{r.name}</div>
                  {#if meta(r)}<div class="sub">{meta(r)}</div>{/if}
                </div></div></td>
                <td class="num">{bytes(r.size)}</td>
                <td class="num"><div class="stack"><span>{r.sources.toLocaleString(lang)}</span>{#if r.complete_sources}<small>{r.complete_sources === 1 ? t("1 complete") : t("{n} complete", { n: r.complete_sources.toLocaleString(lang) })}</small>{/if}</div></td>
                <td class="num">
                  {#if r.known}
                    {@const dl = app.downloads.find((d) => d.hash.toLowerCase() === r.hash.toLowerCase())}
                    <button class="btn small ghost have" title={t(dl ? "Show it in Transfers" : "Show it in the Library")}
                      onclick={() => { if (dl) { app.filter = "all"; app.category = null; } go(dl ? "transfers" : "library"); }}>
                      <Icon name="check" />{t(dl ? (dl.status === "complete" ? "Downloaded" : "Downloading") : "In your library")}</button>
                  {:else}<button class="btn small primary" onclick={() => download(r)}>{t("Download")}</button>{/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table></div>
      {/if}
    {:else}
      <div class="table empty"><h3>{t("Find files on eD2K and Kad")}</h3><p>{t("Type a few words and press Enter. You can also type in the box at the top from any page.")}</p></div>
    {/if}
  </section>
</main>
