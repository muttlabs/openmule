<script lang="ts">
  import { get } from "./api";
  import { t } from "./i18n";
  import Icon from "./Icon.svelte";
  import { picker } from "./picker.svelte";

  type Listing = { path: string; up: string | null; folders: string[] };
  let dlg: HTMLDialogElement;
  let at = $state<Listing | null>(null);
  let error = $state("");

  $effect(() => {
    if (picker.open && !dlg.open) {
      dlg.showModal();
      at = null;
      go(picker.roots ? null : undefined);
    } else if (!picker.open && dlg.open) dlg.close();
  });

  /** `null`: the list of roots; `undefined`: wherever the server starts. */
  async function go(path: string | null | undefined) {
    error = "";
    if (path === null) { at = { path: "", up: null, folders: picker.roots ?? [] }; return; }
    try {
      at = await get<Listing>(`/folders${path === undefined ? "" : `?path=${encodeURIComponent(path)}`}`);
    } catch (e) { error = (e as Error).message; }
  }
  /** Up from a root is the list of roots; without roots, the parent. */
  const up = $derived(at && (picker.roots ? (at.path ? (picker.roots.includes(at.path) ? null : at.up) : undefined) : at.up ?? undefined));
  const name = (p: string) => (at?.path ? p.split(/[\\/]/).pop() || p : p);
  const done = (v: string | null) => { picker.open = false; const r = picker.resolve; picker.resolve = () => {}; r(v); };
</script>

<dialog bind:this={dlg} class="confirm" aria-labelledby="folder-title"
  oncancel={(e) => { e.preventDefault(); done(null); }} onclick={(e) => e.target === dlg && done(null)}>
  <h2 id="folder-title">{t("Choose a folder")}</h2>
  <p class="path">{at?.path || " "}</p>
  {#if error}<p role="alert">{error}</p>{/if}
  <ul>
    {#if at && up !== undefined}<li><button type="button" onclick={() => go(up)}><Icon name="up" />{t("Back")}</button></li>{/if}
    {#each at?.folders ?? [] as f (f)}
      <li><button type="button" onclick={() => go(f)}><Icon name="folder" />{name(f)}</button></li>
    {:else}
      {#if at}<li class="muted">{t("No folders in here.")}</li>{/if}
    {/each}
  </ul>
  <div class="actions">
    <button type="button" class="btn" onclick={() => done(null)}>{t("Cancel")}</button>
    <button type="button" class="btn primary" disabled={!at?.path} onclick={() => done(at!.path)}>{t("Choose this folder")}</button>
  </div>
</dialog>

<style>
  .path { overflow-wrap: anywhere; }
  ul { list-style: none; margin: 10px 0 0; padding: 4px; height: min(320px, 50dvh); overflow: auto; border: 1px solid var(--line); border-radius: 8px; }
  li.muted { padding: 8px; font-size: 13px; color: var(--muted); }
  li button { display: flex; align-items: center; gap: 8px; width: 100%; padding: 7px 8px; border: 0; border-radius: 6px; background: none; color: inherit; font: inherit; font-size: 13px; text-align: start; cursor: pointer; overflow-wrap: anywhere; }
  li button:hover { background: color-mix(in srgb, var(--ink) 6%, transparent); }
  li :global(svg) { flex: none; width: 16px; height: 16px; fill: none; stroke: var(--ed2k); stroke-width: 1.8; }
</style>
