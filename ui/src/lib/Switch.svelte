<script lang="ts">
  let { checked = $bindable(), label, hint = "" }: { checked: boolean; label: string; hint?: string } = $props();
</script>

<label class="switch">
  <input type="checkbox" bind:checked />
  <span class="toggle" class:on={checked}></span>
  <span class="label">{label}{#if hint}<small>{hint}</small>{/if}</span>
</label>
