<script lang="ts">
  import { t } from "./i18n";
  import { fail } from "./state.svelte";
  import { local, pickFolder } from "./desktop";
  import { pickServerFolder } from "./picker.svelte";

  let { onpick, label = t("Choose…") }: { onpick: (path: string) => void; label?: string } = $props();
</script>

<button type="button" class="btn" onclick={() => (local ? pickFolder() : pickServerFolder()).then((p) => p && onpick(p), fail)}>{label}</button>
