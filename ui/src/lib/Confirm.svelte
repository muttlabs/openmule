<script lang="ts">
  import { ask } from "./ask.svelte";
  import { t } from "./i18n";

  let dlg: HTMLDialogElement;
  let no: HTMLButtonElement;
  $effect(() => {
    if (ask.open && !dlg.open) { dlg.showModal(); no.focus(); } // the safe choice has the focus
    else if (!ask.open && dlg.open) dlg.close();
  });
  const done = (v: boolean) => { ask.open = false; const r = ask.resolve; ask.resolve = () => {}; r(v); };
</script>

<dialog bind:this={dlg} class="confirm" aria-labelledby="confirm-title" aria-describedby="confirm-body"
  oncancel={(e) => { e.preventDefault(); done(false); }} onclick={(e) => e.target === dlg && done(false)}>
  <h2 id="confirm-title">{ask.title}</h2>
  {#if ask.body}<p id="confirm-body">{ask.body}</p>{/if}
  <div class="actions">
    <button class="btn" bind:this={no} onclick={() => done(false)}>{ask.no || t("Cancel")}</button>
    <button class="btn" class:danger={ask.danger} class:primary={!ask.danger} onclick={() => done(true)}>{ask.ok}</button>
  </div>
</dialog>
