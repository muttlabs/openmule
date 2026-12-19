<script lang="ts">
  import { t } from "./i18n";
  import { put } from "./api";
  import { act } from "./state.svelte";
  import type { Priority } from "./types";

  // `upload` adds eMule's very low / release levels, which only uploads have.
  let { path, value, now, upload = false }: { path: string; value: Priority; now: Priority; upload?: boolean } = $props();

  const LABEL: Record<Priority, string> = {
    very_low: t("Very low"), low: t("Low"), normal: t("Normal"), high: t("High"), very_high: t("Release"), auto: t("Auto"),
  };
  const levels = $derived<Priority[]>(
    upload ? ["auto", "very_low", "low", "normal", "high", "very_high"] : ["auto", "low", "normal", "high"],
  );
  const set = (e: Event) => {
    const priority = (e.currentTarget as HTMLSelectElement).value as Priority;
    act(() => put(path, { priority }), t("Priority: {p}", { p: LABEL[priority] }));
  };
</script>

<select class="input" style="width:auto" aria-label={t(upload ? "Upload priority" : "Download priority")} {value} onchange={set}>
  {#each levels as p (p)}
    <option value={p}>{p === "auto" ? t("Auto ({p})", { p: LABEL[now] }) : LABEL[p]}</option>
  {/each}
</select>
