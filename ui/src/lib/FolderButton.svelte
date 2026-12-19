<script lang="ts">
  import { t } from "./i18n";
  import { fail } from "./state.svelte";
  import { canPick, pickFolder } from "./folder";

  let { onpick, label = t("Choose…") }: { onpick: (path: string) => void; label?: string } = $props();
</script>

{#if canPick}
  <button type="button" class="btn" onclick={() => pickFolder().then((p) => p && onpick(p), fail)}>{label}</button>
{/if}
