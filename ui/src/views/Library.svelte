<script lang="ts">
  import { lang, t } from "../lib/i18n";
  import { get, post } from "../lib/api";
  import { bytes, copy, ftype } from "../lib/format";
  import { act, app, fail, poll, toast } from "../lib/state.svelte";
  import { Selection } from "../lib/selection";
  import type { Config, SharedFile } from "../lib/types";
  import Icon from "../lib/Icon.svelte";
  import Notes from "../lib/Notes.svelte";
  import Priority from "../lib/Priority.svelte";
  import ColumnHead from "../lib/ColumnHead.svelte";
  import { Rows } from "../lib/virtual.svelte";
  import { byNum, byText, Columns } from "../lib/columns.svelte";
  import { openMenu, type MenuItem } from "../lib/menu.svelte";
  import { move, remove, rename, save, shareMenu } from "../lib/files";
  import Inside from "../lib/Inside.svelte";
  import { kindOf, playable } from "../lib/player";
  import { play } from "../lib/playing.svelte";
  import { local, openFile, reveal } from "../lib/desktop";

  let files = $state<SharedFile[]>([]);
  let filter = $state("");
  let loaded = $state(false);
  const sel = new Selection();

  const PRIO_RANK = { very_low: 0, low: 1, normal: 2, high: 3, very_high: 4, auto: 2 };
  const PRIO = { very_low: "Very low", low: "Low", normal: "Normal", high: "High", very_high: "Release", auto: "Auto" };
  const cols = new Columns<SharedFile>("library", [
    { id: "name", label: "Name", always: true, sort: byText((f) => f.name) },
    { id: "size", label: "Size", width: 100, num: true, sort: byNum((f) => f.size), desc: true },
    { id: "requests", label: "Requests", width: 150, num: true, hide: "sm", sort: byNum((f) => f.requests), desc: true },
    { id: "uploaded", label: "Uploaded", width: 110, num: true, sort: byNum((f) => f.uploaded), desc: true },
    { id: "priority", label: "Priority", width: 110, hide: "md", off: true, sort: byNum((f) => PRIO_RANK[f.priority_now]), desc: true },
    { id: "rating", label: "Rating", width: 90, hide: "md", off: true, sort: byNum((f) => f.rating), desc: true },
    { id: "folder", label: "Folder", width: 220, hide: "md", off: true, sort: byText((f) => f.path) },
  ], { id: "uploaded", dir: -1 });
  const shown = $derived(cols.sorted(files.filter((f) => f.name.toLowerCase().includes(filter.toLowerCase()))));
  const hashes = $derived(shown.map((f) => f.hash));
  const picked = $derived(sel.picked(shown, (f) => f.hash));
  // The details panel follows a single picked file.
  const detail = $derived(picked.length === 1 ? picked[0] : null);
  const win = new Rows();
  const w = $derived(win.range(shown.length));
  const dirOf = (p: string) => p.replace(/[\\/][^\\/]*$/, "");

  const view = (f: SharedFile) => play({ hash: f.hash, name: f.name, partial: false });
  const viewLabel = (f: SharedFile) => t(playable(f.name) ? "Play" : "Preview");
  const moveThem = (fs: SharedFile[]) => get<Config>("/config").then((c) => move(fs, c)).catch(fail);
  const removeThem = (fs: SharedFile[]) => remove(fs).then((done) => { if (done) sel.clear(); });
  const desk = (f: () => unknown) => () => Promise.resolve().then(f).catch(fail);
  function rowMenu(e: MouseEvent, f: SharedFile) {
    if (!sel.keys.has(f.hash)) sel.click({}, f.hash, hashes);
    const many = picked.length > 1, fs = many ? picked : [f];
    const items: MenuItem[] = [];
    if (local && !many) items.push({ label: t("Open"), icon: "open", run: desk(() => openFile(f.path)) },
      { label: t("Show in folder"), icon: "folder", run: desk(() => reveal(f.path)) });
    else if (!many && kindOf(f.name)) items.push({ label: viewLabel(f), icon: "play", run: () => view(f) });
    if (!local) items.push({ label: t("Save to this device"), icon: "down", run: () => save(fs) });
    items.push(many ? { label: t("Copy links"), icon: "copy", run: () => copy(fs.map((x) => x.link).join("\n")).then(() => toast(t("Links copied")), fail) }
      : { label: t("Copy link"), icon: "copy", run: () => copyLink(f) });
    items.push("-");
    if (!many) items.push({ label: t("Rename…"), icon: "sliders", run: () => rename(f) });
    items.push({ label: t("Move…"), icon: "folder", run: () => moveThem(fs) },
      { label: t("Delete…"), icon: "trash", danger: true, run: () => removeThem(fs) });
    if (!local && !many) items.push("-", ...shareMenu(f));
    openMenu(e, items);
  }
  const total = $derived(files.reduce((n, f) => n + f.size, 0));

  async function load() {
    try { files = await get<SharedFile[]>("/library"); loaded = true; } catch { /* shell shows it */ }
  }
  $effect(() => poll(load, 5000));
  $effect(() => { app.tick; load(); });

  const copyLink = (f: SharedFile) => copy(f.link).then(() => toast(t("Link copied")), fail);

  // Collections: eMule's .emulecollection files, a set of files to download together.
  let picker: HTMLInputElement;
  async function importCollection(e: Event) {
    const file = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!file) return;
    const buf = new Uint8Array(await file.arrayBuffer());
    let bin = "";
    for (const b of buf) bin += String.fromCharCode(b);
    await act(() => post<{ name: string; added: number; skipped: number }>("/collections", { data: btoa(bin) }),
      (r) => `${r.name || file.name}: ${t("{n} downloads started", { n: r.added })}${r.skipped ? `, ${t("{n} already here", { n: r.skipped })}` : ""}`);
    picker.value = "";
  }
  async function exportCollection() {
    const name = filter.trim() || t("My files");
    const r = await act(() => post<{ file_name: string; data: string }>("/collections/export", { name, hashes: shown.map((f) => f.hash) }));
    if (!r) return;
    const bytes = Uint8Array.from(atob(r.data), (c) => c.charCodeAt(0));
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([bytes], { type: "application/octet-stream" }));
    a.download = r.file_name;
    a.click();
    URL.revokeObjectURL(a.href);
  }
</script>

<main class="content">
  <section class="pane">
    <div class="pagehead">
      <div><h1>{t("Library")}</h1><p>{t(files.length === 1 ? "1 shared file" : "{n} shared files", { n: files.length.toLocaleString(lang) })} · {bytes(total)}. {t("Finished downloads are shared automatically.")}</p></div>
      <div class="actions">
        <button class="btn" onclick={() => (location.hash = "/settings?s=folders")}>{t("Shared folders")}</button>
        <button class="btn" onclick={() => act(() => post("/library/rescan"), t("Rescanning shared folders"))}>{t("Rescan")}</button>
        <button class="btn" onclick={() => picker.click()} title={t("Download every file of an eMule collection")}>{t("Import collection")}</button>
        {#if shown.length}<button class="btn" onclick={exportCollection} title={t("Save the files listed below as an eMule collection others can import")}>{t("Save as collection")}</button>{/if}
        <input type="file" accept=".emulecollection,.txt" bind:this={picker} onchange={importCollection} hidden />
      </div>
    </div>
    <div class="row">
      <input class="input" bind:value={filter} placeholder={t("Filter by name")} aria-label={t("Filter files")} style="max-width:360px" />
      {#if picked.length > 1}
        <span class="muted">{t("{n} selected", { n: picked.length })}</span>
        {#if !local}<button class="btn" onclick={() => save(picked)}>{t("Save to this device")}</button>{/if}
        <button class="btn" onclick={() => moveThem(picked)}>{t("Move…")}</button>
        <button class="btn danger" onclick={() => removeThem(picked)}>{t("Delete…")}</button>
        <button class="btn ghost" onclick={() => sel.clear()}>{t("Clear selection")}</button>
      {/if}
    </div>
    {#if loaded && files.length === 0}
      <div class="table empty"><h3>{t("You are not sharing anything yet")}</h3><p>{t("Add a folder in Settings → Sharing. Sharing earns you credits, so others let you download sooner.")}</p></div>
    {:else}
      <div class="table"><table class="list" style:min-width="{cols.minWidth + 36}px">
        <ColumnHead {cols} pick={{ all: picked.length > 0 && picked.length === shown.length, some: picked.length > 0, set: (on) => sel.all(hashes, on) }} />
        <tbody {@attach win.attach}>
          {#if w.before}<tr class="spacer" aria-hidden="true"><td style:height="{w.before}px"></td></tr>{/if}
          {#each shown.slice(w.start, w.end) as f (f.hash)}
            {@const on = sel.keys.has(f.hash)}
            <tr class:sel={on} onclick={(e) => sel.click(e, f.hash, hashes)} onmousedown={(e) => { if (e.shiftKey) e.preventDefault(); }} oncontextmenu={(e) => rowMenu(e, f)}
              ondblclick={() => local ? openFile(f.path).catch(fail) : kindOf(f.name) && view(f)} aria-selected={on}>
              <td class="rowpick"><input type="checkbox" checked={on} aria-label={t("Select {name}", { name: f.name })}
                onclick={(e) => { e.stopPropagation(); if (e.shiftKey) { e.preventDefault(); sel.click({ shiftKey: true, ctrlKey: true }, f.hash, hashes); } else sel.toggle(f.hash); }} /></td>
              {#each cols.visible as c (c.id)}
                <td class={cols.cls(c)}>
                  {#if c.id === "name"}
                    {@const [cls, label] = ftype(f.name)}
                    <div class="name"><span class="ftype {cls}">{label}</span><div><div class="t" title={f.name}>{f.name}</div>{#if f.comment}<div class="sub muted">{f.comment}</div>{/if}</div></div>
                  {:else if c.id === "size"}{bytes(f.size)}
                  {:else if c.id === "requests"}{f.requests.toLocaleString(lang)} <span class="muted">/ {t("{n} accepted", { n: f.accepted.toLocaleString(lang) })}</span>
                  {:else if c.id === "uploaded"}{f.uploaded ? bytes(f.uploaded) : "–"}
                  {:else if c.id === "priority"}{t(PRIO[f.priority_now])}{#if f.priority === "auto"} <small class="muted">{t("auto")}</small>{/if}
                  {:else if c.id === "rating"}{#if f.rating}<span style="color:var(--queued)">{"★".repeat(f.rating)}</span>{:else}<span class="muted">–</span>{/if}
                  {:else if c.id === "folder"}<span class="muted" title={f.path}>{dirOf(f.path)}</span>{/if}
                </td>
              {/each}
              {#if cols.filler}<td class="filler"></td>{/if}
            </tr>
          {/each}
          {#if w.after}<tr class="spacer" aria-hidden="true"><td style:height="{w.after}px"></td></tr>{/if}
        </tbody>
      </table></div>
    {/if}
  </section>

  {#if detail}
    {@const f = detail}
    <aside class="drawer" aria-label={t("File details")}>
      <div class="row">
        <h2 style="word-break:break-word">{f.name}</h2>
        <button class="icon-btn close" aria-label={t("Close details")} onclick={() => sel.clear()}><Icon name="close" /></button>
      </div>
      <dl class="kv">
        <dt>{t("Size")}</dt><dd>{bytes(f.size)}</dd>
        <dt>{t("Uploaded")}</dt><dd>{f.uploaded ? bytes(f.uploaded) : "–"}</dd>
        <dt>{t("Requests")}</dt><dd>{f.requests} ({t("{n} accepted", { n: f.accepted })})</dd>
        <dt>{t("Priority")}</dt><dd><Priority path={`/library/${f.hash}/priority`} value={f.priority} now={f.priority_now} upload /></dd>
        <dt>{t("Hash")}</dt><dd style="font-family:ui-monospace,monospace;font-size:11.5px">{f.hash}</dd>
      </dl>
      {#if playable(f.name)}{#key f.hash}<Inside hash={f.hash} />{/key}{/if}
      <Notes hash={f.hash} mine={{ rating: f.rating, comment: f.comment }} />
      <div class="actions">{#if !local}{#if kindOf(f.name)}<button class="btn primary" onclick={() => view(f)}>{viewLabel(f)}</button>{/if}<button class="btn" onclick={() => save([f])}>{t("Save to this device")}</button>{/if}<button class="btn ghost" onclick={() => copyLink(f)}>{t("Copy link")}</button></div>
    </aside>
  {/if}
</main>
