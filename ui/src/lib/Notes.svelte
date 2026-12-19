<script lang="ts">
  import { t } from "./i18n";
  import { get, post, put } from "./api";
  import { act, poll } from "./state.svelte";
  import type { Note } from "./types";

  // `mine` set: our own rating/comment is editable (shared files).
  let { hash, mine }: { hash: string; mine?: { rating: number; comment: string } } = $props();

  let notes = $state<Note[]>([]);
  let looking = $state(false);
  let rating = $state(0);
  let comment = $state("");
  // Reset the editor only when the saved note (or the file) changes, not on every refresh.
  let seen = "";
  $effect(() => {
    const key = `${hash}|${mine?.rating}|${mine?.comment}`;
    if (key !== seen) { seen = key; rating = mine?.rating ?? 0; comment = mine?.comment ?? ""; }
  });
  const dirty = $derived(mine != null && (rating !== mine.rating || comment !== mine.comment));

  async function load() { notes = await get<Note[]>(`/notes/${hash}`).catch(() => notes); }
  $effect(() => { hash; return poll(load, 3000); });

  async function find() {
    looking = true;
    await act(() => post(`/notes/${hash}`));
    setTimeout(() => (looking = false), 8000);
  }

  const save = () => act(() => put(`/library/${hash}/note`, { rating, comment }), t("Saved. Others see it when they ask for the file."));
  const stars = (n: number) => "★".repeat(n) + "☆".repeat(5 - n);
</script>

{#if mine}
  <div class="section"><h3>{t("Your rating")}</h3>
    <div class="row" role="radiogroup" aria-label={t("Your rating")} style="gap:2px">
      {#each [1, 2, 3, 4, 5] as n}
        <button class="icon-btn" role="radio" aria-checked={rating === n} aria-label={t(n > 1 ? "{n} stars" : "1 star", { n })}
          style="font-size:20px;color:{n <= rating ? 'var(--queued)' : 'var(--muted)'}"
          onclick={() => (rating = rating === n ? 0 : n)}>{n <= rating ? "★" : "☆"}</button>
      {/each}
    </div>
    <label class="field" style="margin-top:8px"><span>{t("Comment")}</span>
      <input class="input" maxlength="128" bind:value={comment} placeholder={t("Good quality, correct name…")} />
    </label>
    {#if dirty}<button class="btn primary small" style="margin-top:8px" onclick={save}>{t("Save")}</button>{/if}
  </div>
{/if}

<div class="section">
  <div class="row"><h3 style="margin:0">{t("Comments")}</h3>
    <button class="btn small ghost" style="margin-left:auto" disabled={looking} onclick={find}>{t(looking ? "Looking…" : "Find on Kad")}</button>
  </div>
  {#if notes.length === 0}
    <p class="muted" style="margin:6px 0 0;font-size:13px">{t("No comments yet. Sources send theirs when you download; Kad has more.")}</p>
  {:else}
    <div class="sources" style="margin-top:8px">
      {#each notes as n, i (i)}
        <div style="grid-template-columns:auto 1fr">
          <span style="color:var(--queued)" aria-label={t("{n} of 5 stars", { n: n.rating })}>{n.rating ? stars(n.rating) : ""}</span>
          <span><b>{n.by}</b>{#if n.comment}: {n.comment}{/if}{#if n.name}<span class="muted"> · {n.name}</span>{/if}</span>
        </div>
      {/each}
    </div>
  {/if}
</div>
