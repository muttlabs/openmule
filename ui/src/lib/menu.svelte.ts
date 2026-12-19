// One context menu for the whole app, so right-click never shows the browser's own menu.
export type MenuItem =
  | { label: string; icon?: string; run: () => unknown; danger?: boolean; disabled?: boolean; checked?: boolean }
  | { header: string }
  | "-";

export const menu = $state({
  open: false, x: 0, y: 0, end: false, items: [] as MenuItem[], anchor: null as HTMLElement | null,
});

/** At the pointer, for right-clicks. */
export function openMenu(e: MouseEvent, items: MenuItem[]) {
  e.preventDefault();
  e.stopPropagation();
  Object.assign(menu, { open: true, x: e.clientX, y: e.clientY, end: false, items, anchor: null });
}

/** Under a button; a second click closes it. `end` lines it up with the button's right edge. */
export function menuAt(el: HTMLElement, items: MenuItem[], end = false) {
  if (menu.open && menu.anchor === el) { menu.open = false; return; }
  const r = el.getBoundingClientRect();
  Object.assign(menu, { open: true, x: end ? r.right : r.left, y: r.bottom + 4, end, items, anchor: el });
}
