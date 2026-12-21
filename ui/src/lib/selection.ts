// Rows picked in a table: a click picks one, Ctrl/Cmd+click adds or drops one, Shift+click
// picks the range from the last one clicked. Keys of rows that went away are harmless:
// `picked` only returns rows still shown.
import { SvelteSet } from "svelte/reactivity";

type Mods = { shiftKey?: boolean; ctrlKey?: boolean; metaKey?: boolean };

export class Selection {
  keys = new SvelteSet<string>();
  /** Where a Shift range starts. */
  anchor: string | null = null;
  /** The row last moved to, for Shift+arrows. */
  cursor: string | null = null;

  click(e: Mods, key: string, order: string[]) {
    const add = e.ctrlKey || e.metaKey;
    const from = this.anchor ? order.indexOf(this.anchor) : -1;
    if (e.shiftKey && from >= 0) {
      const to = order.indexOf(key);
      if (!add) this.keys.clear();
      for (const k of order.slice(Math.min(from, to), Math.max(from, to) + 1)) this.keys.add(k);
    } else {
      if (add) this.toggle(key);
      else { this.keys.clear(); this.keys.add(key); }
      this.anchor = key;
    }
    this.cursor = key;
  }

  toggle(key: string) {
    if (!this.keys.delete(key)) this.keys.add(key);
    this.anchor = this.cursor = key;
  }

  /** All of `order`, or none. */
  all(order: string[], on: boolean) {
    this.keys.clear();
    if (on) for (const k of order) this.keys.add(k);
  }

  clear() {
    this.keys.clear();
    this.anchor = this.cursor = null;
  }

  picked<T>(rows: T[], key: (r: T) => string): T[] {
    return rows.filter((r) => this.keys.has(key(r)));
  }
}
