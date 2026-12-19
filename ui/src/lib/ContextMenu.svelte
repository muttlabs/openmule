<script lang="ts">
  import { menu, type MenuItem } from "./menu.svelte";
  import Icon from "./Icon.svelte";

  let el: HTMLDivElement | undefined = $state();
  let left = $state(0);
  let top = $state(0);

  const close = (refocus = false) => {
    menu.open = false;
    if (refocus) menu.anchor?.focus();
  };

  $effect(() => {
    void menu.items; void menu.x; void menu.y;
    if (!menu.open || !el) return;
    const w = el.offsetWidth, h = el.offsetHeight;
    left = Math.max(8, Math.min(menu.end ? menu.x - w : menu.x, innerWidth - w - 8));
    top = Math.max(8, Math.min(menu.y, innerHeight - h - 8));
    el.querySelector<HTMLElement>("button:not(:disabled)")?.focus({ preventScroll: true });
    const outside = (e: Event) => {
      const n = e.target as Node;
      if (!el?.contains(n) && !menu.anchor?.contains(n)) close();
    };
    const dismiss = () => close();
    addEventListener("pointerdown", outside, true);
    addEventListener("blur", dismiss);
    addEventListener("resize", dismiss);
    addEventListener("wheel", dismiss, { passive: true });
    return () => {
      removeEventListener("pointerdown", outside, true);
      removeEventListener("blur", dismiss);
      removeEventListener("resize", dismiss);
      removeEventListener("wheel", dismiss);
    };
  });

  function key(e: KeyboardEvent) {
    const items = [...el!.querySelectorAll<HTMLElement>("button:not(:disabled)")];
    const i = items.indexOf(document.activeElement as HTMLElement);
    if (e.key === "Escape" || e.key === "Tab") { e.preventDefault(); close(true); }
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      items[(i + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length]?.focus();
    } else if (e.key === "Home" || e.key === "End") { e.preventDefault(); items[e.key === "Home" ? 0 : items.length - 1]?.focus(); }
  }

  const run = (it: Extract<MenuItem, { label: string }>) => { close(true); it.run(); };
</script>

{#if menu.open}
  <div class="ctxmenu" role="menu" tabindex="-1" bind:this={el} style:left="{left}px" style:top="{top}px"
    onkeydown={key} oncontextmenu={(e) => e.preventDefault()}>
    {#each menu.items as it, i (i)}
      {#if it === "-"}<div class="sep" role="separator"></div>
      {:else if "header" in it}<div class="hd">{it.header}</div>
      {:else}
        <button role={it.checked === undefined ? "menuitem" : "menuitemcheckbox"} aria-checked={it.checked} tabindex="-1"
          class:danger={it.danger} disabled={it.disabled} onclick={() => run(it)}>
          <span class="ic">{#if it.checked}<Icon name="check" />{:else if it.icon}<Icon name={it.icon} />{/if}</span>{it.label}
        </button>
      {/if}
    {/each}
  </div>
{/if}
