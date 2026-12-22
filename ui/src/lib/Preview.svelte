<script lang="ts">
  // Pictures, PDFs, text and what is inside an archive.
  import { get, mediaUrl } from "./api";
  import { bytes } from "./format";
  import { t } from "./i18n";
  import type { Kind } from "./player";

  let { hash, name, kind }: { hash: string; name: string; kind: Kind } = $props();
  type Listing = { entries: { name: string; size: number }[]; more: boolean; encrypted: boolean };

  const LIMIT = 256 * 1024;
  let error = $state("");
  let text = $state<string | null>(null);
  let cut = $state(false);
  let pdf = $state("");
  let inside = $state<Listing | null>(null);

  async function load(signal: AbortSignal) {
    if (kind === "archive") { inside = await get<Listing>(`/media/${hash}/contents`); return; }
    const r = await fetch(mediaUrl(`/media/${hash}`), { signal, headers: kind === "text" ? { Range: `bytes=0-${LIMIT - 1}` } : {} });
    // An empty file has no first bytes to give.
    if (!r.ok && r.status !== 416) throw new Error(t("This file can't be shown."));
    if (kind === "pdf") {
      const blob = new Blob([await r.arrayBuffer()], { type: "application/pdf" });
      if (!signal.aborted) pdf = URL.createObjectURL(blob);
      return;
    }
    const data = r.ok ? new Uint8Array(await r.arrayBuffer()) : new Uint8Array();
    cut = data.length === LIMIT;
    // The cut may split a letter: `stream` leaves it out instead of failing.
    try { text = new TextDecoder("utf-8", { fatal: true }).decode(data, { stream: cut }); }
    catch { text = new TextDecoder("windows-1252").decode(data); }
  }
  $effect(() => {
    if (kind === "image") return;
    const stop = new AbortController();
    load(stop.signal).catch((e) => { if (!stop.signal.aborted) error = e.message; });
    return () => { stop.abort(); if (pdf) URL.revokeObjectURL(pdf); };
  });
</script>

{#if error}<p class="note" role="alert">{error}</p>
{:else if kind === "image"}<img src={mediaUrl(`/media/${hash}`)} alt={name} onerror={() => (error = t("This file can't be shown."))} />
{:else if pdf}<iframe src={pdf} title={name}></iframe>
{:else if text !== null}<pre>{text}{#if cut}{"\n…"}{/if}</pre>
{:else if inside?.encrypted}<p class="note">{t("The names inside are protected with a password.")}</p>
{:else if inside}
  <div class="scroll"><table class="list mini">
    <thead><tr><th>{t("Name")}</th><th class="num" style="width:110px">{t("Size")}</th></tr></thead>
    <tbody>{#each inside.entries as e, i (i)}<tr><td title={e.name}>{e.name}</td><td class="num">{bytes(e.size)}</td></tr>{/each}</tbody>
  </table>{#if inside.more}<p class="note">{t("There are more files than fit here.")}</p>{/if}</div>
{:else}<p class="note" role="status">{t("Preparing…")}</p>{/if}

<style>
  img, iframe, pre, .scroll { display: block; margin: 12px 0; max-width: 100%; }
  img { margin-inline: auto; max-height: calc(100dvh - 160px); object-fit: contain; }
  iframe { width: 100%; height: calc(100dvh - 160px); border: 0; border-radius: 8px; background: #fff; }
  pre, .scroll { max-height: calc(100dvh - 160px); overflow: auto; border: 1px solid var(--line); border-radius: 8px; }
  pre { padding: 12px; font: 12.5px/1.5 ui-monospace, monospace; white-space: pre-wrap; overflow-wrap: anywhere; }
  .note { margin: 0; padding: 48px 16px; text-align: center; color: var(--muted); }
</style>
