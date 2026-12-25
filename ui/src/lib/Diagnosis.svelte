<script lang="ts">
  import { get, post } from "./api";
  import { t } from "./i18n";
  import { act, poll } from "./state.svelte";
  import type { Diagnosis } from "./types";

  let d = $state<Diagnosis | null>(null);
  $effect(() => poll(async () => {
    try { d = await get<Diagnosis>("/diagnosis"); } catch { /* shell shows it */ }
  }, 3000));
  const test = async () => (d = (await act(() => post<Diagnosis>("/diagnosis"), t("Testing the connection again"))) ?? d);
  const MARK = { ok: "✓", bad: "✕", unknown: "…" };
  const SAYS = { ok: "Fine", bad: "Problem", unknown: "Not known yet" };
</script>

{#if d}
  <div class="panel diagnosis {d.outcome}">
    <div class="row"><h2 style="margin:0">{t("Connection check")}</h2>
      <button class="btn small" style="margin-inline-start:auto" onclick={test}>{t("Test again")}</button></div>
    <p class="verdict" role="status">{t(d.verdict)}</p>
    {#if d.fixes.length}
      <h3>{t("What to do")}</h3>
      <ol>{#each d.fixes as f (f)}<li>{t(f)}</li>{/each}</ol>
    {/if}
    <ul class="checks">
      {#each d.checks as c (c.name)}
        <li class={c.outcome}><i title={t(SAYS[c.outcome])} aria-label={t(SAYS[c.outcome])} role="img">{MARK[c.outcome]}</i><b>{t(c.name)}</b><span class="muted">{t(c.detail)}</span></li>
      {/each}
    </ul>
  </div>
{/if}
