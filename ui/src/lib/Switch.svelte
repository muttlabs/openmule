<script lang="ts">
  import { t } from "./i18n";
  let { checked = $bindable(), label, hint = "", restart = false }: { checked: boolean; label: string; hint?: string; restart?: boolean } = $props();
</script>

<label class="switch">
  <input type="checkbox" bind:checked />
  <span class="toggle" class:on={checked}></span>
  <span class="label"><span>{label}{#if restart}<span class="restart gap" title={t("Needs a restart")}>↻</span>{/if}</span>{#if hint}<small>{hint}</small>{/if}</span>
</label>
