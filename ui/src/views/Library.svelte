<script lang="ts">
  import { get, post } from "../lib/api";
  import { bytes, copy, ftype } from "../lib/format";
  import { act, app, fail, go, poll, toast } from "../lib/state.svelte";
  import type { SharedFile } from "../lib/types";
  import Icon from "../lib/Icon.svelte";
  import Notes from "../lib/Notes.svelte";
  import Priority from "../lib/Priority.svelte";

  let files = $state<SharedFile[]>([]);
  let filter = $state("");
  let loaded = $state(false);
  let selected = $state<string | null>(null);
  const detail = $derived(files.find((f) => f.hash === selected) ?? null);

  const shown = $derived(
    files.filter((f) => f.name.toLowerCase().includes(filter.toLowerCase())).sort((a, b) => b.uploaded - a.uploaded || a.name.localeCompare(b.name)),
  );
  const total = $derived(files.reduce((n, f) => n + f.size, 0));

  async function load() {
    try { files = await get<SharedFile[]>("/library"); loaded = true; } catch { /* shell shows it */ }
  }
  $effect(() => poll(load, 5000));
  $effect(() => { app.tick; load(); });

  const copyLink = (f: SharedFile) => copy(f.link).then(() => toast("Link copied"), fail);

  // Collections: eMule's .emulecollection files, a set of files to download together.
  let picker: HTMLInputElement;
  async function importCollection(e: Event) {
    const file = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!file) return;
    const buf = new Uint8Array(await file.arrayBuffer());
    let bin = "";
    for (const b of buf) bin += String.fromCharCode(b);
    await act(() => post<{ name: string; added: number; skipped: number }>("/collections", { data: btoa(bin) }),
      (r) => `${r.name || file.name}: ${r.added} download${r.added === 1 ? "" : "s"} started${r.skipped ? `, ${r.skipped} already here` : ""}`);
    picker.value = "";
  }
  async function exportCollection() {
    const name = filter.trim() || "My files";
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
      <div><h1>Library</h1><p>{files.length.toLocaleString()} shared file{files.length === 1 ? "" : "s"} · {bytes(total)}. Finished downloads are shared automatically.</p></div>
      <div class="actions">
        <button class="btn" onclick={() => go("settings")}>Shared folders</button>
        <button class="btn" onclick={() => act(() => post("/library/rescan"), "Rescanning shared folders")}>Rescan</button>
        <button class="btn" onclick={() => picker.click()} title="Download every file of an eMule collection">Import collection</button>
        {#if shown.length}<button class="btn" onclick={exportCollection} title="Save the files listed below as an eMule collection others can import">Save as collection</button>{/if}
        <input type="file" accept=".emulecollection,.txt" bind:this={picker} onchange={importCollection} hidden />
      </div>
    </div>
    <input class="input" bind:value={filter} placeholder="Filter by name" aria-label="Filter files" style="max-width:360px" />
    {#if loaded && files.length === 0}
      <div class="table empty"><h3>You are not sharing anything yet</h3><p>Add a folder in Settings → Sharing. Sharing earns you credits, so others let you download sooner.</p></div>
    {:else}
      <div class="table"><table>
        <thead><tr><th>Name</th><th class="num">Size</th><th class="num hide-sm">Requests</th><th class="num">Uploaded</th><th></th></tr></thead>
        <tbody>
          {#each shown as f (f.hash)}
            {@const [cls, label] = ftype(f.name)}
            <tr class="click" class:sel={selected === f.hash} onclick={() => (selected = f.hash)}>
              <td><div class="name"><span class="ftype {cls}">{label}</span><div><div class="t" title={f.name}>{f.name}</div>{#if f.rating || f.comment}<div class="sub" style="color:var(--queued)">{"★".repeat(f.rating)}{#if f.comment}<span class="muted"> {f.comment}</span>{/if}</div>{/if}</div></div></td>
              <td class="num">{bytes(f.size)}</td>
              <td class="num hide-sm">{f.requests} <span class="muted">/ {f.accepted} accepted</span></td>
              <td class="num">{f.uploaded ? bytes(f.uploaded) : "–"}</td>
              <td class="num"><button class="btn small ghost" onclick={(e) => { e.stopPropagation(); copyLink(f); }}>Copy link</button></td>
            </tr>
          {/each}
        </tbody>
      </table></div>
    {/if}
  </section>

  {#if detail}
    {@const f = detail}
    <aside class="drawer" aria-label="File details">
      <div class="row">
        <h2 style="word-break:break-word">{f.name}</h2>
        <button class="icon-btn close" aria-label="Close details" onclick={() => (selected = null)}><Icon name="close" /></button>
      </div>
      <dl class="kv">
        <dt>Size</dt><dd>{bytes(f.size)}</dd>
        <dt>Uploaded</dt><dd>{f.uploaded ? bytes(f.uploaded) : "–"}</dd>
        <dt>Requests</dt><dd>{f.requests} ({f.accepted} accepted)</dd>
        <dt>Priority</dt><dd><Priority path={`/library/${f.hash}/priority`} value={f.priority} now={f.priority_now} upload /></dd>
        <dt>Hash</dt><dd style="font-family:ui-monospace,monospace;font-size:11.5px">{f.hash}</dd>
      </dl>
      <Notes hash={f.hash} mine={{ rating: f.rating, comment: f.comment }} />
      <div class="actions"><button class="btn ghost" onclick={() => copyLink(f)}>Copy link</button></div>
    </aside>
  {/if}
</main>
