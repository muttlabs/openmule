<script lang="ts">
  import { ask } from "./ask.svelte";
  import { t } from "./i18n";

  let dlg: HTMLDialogElement;
  let no: HTMLButtonElement;
  let input: HTMLInputElement | undefined = $state();
  $effect(() => {
    if (ask.open && !dlg.open) {
      dlg.showModal();
      if (input) { input.focus(); input.setSelectionRange(0, input.value.replace(/\.[^.]*$/, "").length); } // a file's extension stays
      else no.focus(); // the safe choice has the focus
    } else if (!ask.open && dlg.open) dlg.close();
  });
  const done = (v: boolean) => { ask.open = false; const r = ask.resolve; ask.resolve = () => {}; r(v); };
</script>

<dialog bind:this={dlg} class="confirm" aria-labelledby="confirm-title" aria-describedby="confirm-body"
  oncancel={(e) => { e.preventDefault(); done(false); }} onclick={(e) => e.target === dlg && done(false)}>
  <form onsubmit={(e) => { e.preventDefault(); done(true); }}>
    <h2 id="confirm-title">{ask.title}</h2>
    {#if ask.body}<p id="confirm-body">{ask.body}</p>{/if}
    {#if ask.text !== null}<input class="input" style="width:100%" aria-labelledby="confirm-title" bind:this={input} bind:value={ask.text} />{/if}
    <div class="actions">
      <button type="button" class="btn" bind:this={no} onclick={() => done(false)}>{ask.no || t("Cancel")}</button>
      <button class="btn" class:danger={ask.danger} class:primary={!ask.danger}>{ask.ok}</button>
    </div>
  </form>
</dialog>
