<script lang="ts">
  import { t } from "./i18n";
  // The part bar: one segment per part (grouped when a file has many parts).
  let { parts, big = false, max = 24 }: { parts: string; big?: boolean; max?: number } = $props();

  const segs = $derived.by(() => {
    const n = Math.max(1, Math.min(parts.length, max));
    const out: string[] = [];
    for (let i = 0; i < n; i++) {
      const s = parts.slice(Math.floor((i * parts.length) / n), Math.floor(((i + 1) * parts.length) / n)) || " ";
      out.push(/^#+$/.test(s) ? "d" : /[#-]/.test(s) ? "x" : "");
    }
    return out;
  });
</script>

<div class="trail" class:big role="img" aria-label={t("{done} of {total} complete", { done: [...parts].filter((c) => c === "#").length, total: parts.length })}>
  {#each segs as c, i (i)}<i class={c}></i>{/each}
</div>
