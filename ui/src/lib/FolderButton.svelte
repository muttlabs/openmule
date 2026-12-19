<script lang="ts">
  import { t } from "./i18n";
  import { fail } from "./state.svelte";
  import { local, pickFolder } from "./desktop";

  let { onpick, label = t("Choose…") }: { onpick: (path: string) => void; label?: string } = $props();
</script>

{#if local}
  <button type="button" class="btn" onclick={() => pickFolder().then((p) => p && onpick(p), fail)}>{label}</button>
{/if}
