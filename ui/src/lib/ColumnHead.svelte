<script lang="ts" generics="T">
  import type { Columns } from "./columns.svelte";
  import { openMenu } from "./menu.svelte";
  import { t } from "./i18n";

  // Click a header to sort, drag it to move it, drag its right edge to resize; right-click to show or hide columns.
  let { cols }: { cols: Columns<T> } = $props();

  let dragging = $state<string | null>(null);
  let over = $state<string | null>(null);
  let resizing = false;

  function grab(e: PointerEvent, id: string) {
    e.preventDefault();
    e.stopPropagation();
    resizing = true;
    const th = (e.currentTarget as HTMLElement).parentElement!;
    const x0 = e.clientX, w0 = th.offsetWidth;
    const move = (ev: PointerEvent) => cols.resize(id, Math.max(56, w0 + ev.clientX - x0));
    const up = () => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      resizing = false;
      cols.save();
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
  }

  const headMenu = (e: MouseEvent) => openMenu(e, [
    { header: t("Columns") },
    ...cols.defs.filter((c) => c.label).map((c) => ({ label: t(c.label), checked: cols.shown(c.id), disabled: c.always, run: () => cols.toggle(c.id) })),
    "-",
    { label: t("Restore default columns"), run: () => cols.reset() },
  ]);
</script>

<thead><tr>
  {#each cols.visible as c (c.id)}
    {@const dir = cols.s.sort?.id === c.id ? cols.s.sort.dir : 0}
    {@const w = cols.width(c)}
    <th class={[c.num && "num", c.hide && `hide-${c.hide}`, `col-${c.id}`, !w && "fill", over === c.id && dragging !== c.id && "drop"]}
      style:width={w ? `${w}px` : null}
      aria-sort={dir ? (dir > 0 ? "ascending" : "descending") : c.sort ? "none" : undefined}
      draggable="true"
      ondragstart={(e) => { if (resizing) { e.preventDefault(); return; } dragging = c.id; e.dataTransfer!.effectAllowed = "move"; e.dataTransfer!.setData("text/plain", c.id); }}
      ondragover={(e) => { if (dragging) { e.preventDefault(); over = c.id; } }}
      ondrop={(e) => { e.preventDefault(); if (dragging) cols.move(dragging, c.id); dragging = over = null; }}
      ondragend={() => (dragging = over = null)}
      oncontextmenu={headMenu}>
      {#if c.sort}
        <button class="th-sort" onclick={() => cols.sortBy(c.id)}>{t(c.label)}{#if dir}<span class="arrow" aria-hidden="true">{dir > 0 ? "▲" : "▼"}</span>{/if}</button>
      {:else}<span class="th-label">{c.label ? t(c.label) : ""}</span>{/if}
      <span class="grip" aria-hidden="true" title={t("Drag to resize, double-click to reset")} onpointerdown={(e) => grab(e, c.id)} ondblclick={() => cols.unsize(c.id)}></span>
    </th>
  {/each}
  {#if cols.filler}<th class="filler" aria-hidden="true"></th>{/if}
</tr></thead>
