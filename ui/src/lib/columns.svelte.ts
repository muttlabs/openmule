// Table columns the user can resize, reorder, hide and sort by; remembered per table.
export interface Col<T> {
  id: string;
  label: string;
  /** Pixels; leave out for the column that takes the space left (the name) until the user sizes it. */
  width?: number;
  num?: boolean;
  /** Dropped on narrow windows. */
  hide?: "sm" | "md";
  /** Can't be hidden. */
  always?: boolean;
  /** Starts hidden. */
  off?: boolean;
  sort?: (a: T, b: T) => number;
  /** Sorts high to low on the first click (numbers). */
  desc?: boolean;
}
type Sort = { id: string; dir: 1 | -1 } | null;
interface Saved { order: string[]; hidden: string[]; widths: Record<string, number>; sort: Sort }

export class Columns<T> {
  s = $state<Saved>({ order: [], hidden: [], widths: {}, sort: null });
  #key: string;
  #defaults: Saved;

  constructor(key: string, readonly defs: Col<T>[], sort: Sort = null) {
    this.#key = `openmule.cols.${key}`;
    this.#defaults = { order: defs.map((d) => d.id), hidden: defs.filter((d) => d.off).map((d) => d.id), widths: {}, sort };
    let saved: Partial<Saved> = {};
    try { saved = JSON.parse(localStorage.getItem(this.#key) ?? "{}"); } catch { /* start over */ }
    const s = { ...structuredClone(this.#defaults), ...saved };
    // Columns added in a later version show up at the end; removed ones go away.
    s.order = [...s.order.filter((id) => defs.some((d) => d.id === id)), ...this.#defaults.order.filter((id) => !s.order.includes(id))];
    this.s = s;
  }

  get visible(): Col<T>[] {
    return this.s.order.filter((id) => !this.s.hidden.includes(id)).map((id) => this.defs.find((d) => d.id === id)!);
  }
  width(c: Col<T>): number | undefined { return this.s.widths[c.id] ?? c.width; }
  /** Every column has a width (the name was resized): an empty last column takes the space left. */
  get filler(): boolean { return this.visible.every((c) => this.width(c)); }
  /** Below this the table scrolls sideways instead of squeezing the name. */
  get minWidth(): number { return this.visible.reduce((n, c) => n + (this.width(c) ?? 240), 0); }
  shown(id: string): boolean { return !this.s.hidden.includes(id); }

  sorted(list: T[]): T[] {
    const s = this.s.sort;
    const by = s && this.defs.find((d) => d.id === s.id)?.sort;
    return by ? [...list].sort((a, b) => by(a, b) * s.dir) : list;
  }

  sortBy(id: string) {
    const c = this.defs.find((d) => d.id === id);
    if (!c?.sort) return;
    this.s.sort = this.s.sort?.id === id ? { id, dir: this.s.sort.dir === 1 ? -1 : 1 } : { id, dir: c.desc ? -1 : 1 };
    this.save();
  }
  resize(id: string, w: number) { this.s.widths[id] = Math.round(w); }
  /** Back to the default width (for the name: the space left). */
  unsize(id: string) { delete this.s.widths[id]; this.save(); }
  toggle(id: string) {
    this.s.hidden = this.shown(id) ? [...this.s.hidden, id] : this.s.hidden.filter((x) => x !== id);
    this.save();
  }
  /** Puts `id` where `before` is. */
  move(id: string, before: string) {
    if (id === before) return;
    const o = this.s.order.filter((x) => x !== id);
    o.splice(o.indexOf(before) + (this.s.order.indexOf(id) < this.s.order.indexOf(before) ? 1 : 0), 0, id);
    this.s.order = o;
    this.save();
  }
  reset() { this.s = structuredClone(this.#defaults); localStorage.removeItem(this.#key); }
  save() { localStorage.setItem(this.#key, JSON.stringify(this.s)); }

  /** Classes for a body cell, matching its header. */
  cls(c: Col<T>): string {
    return [c.num && "num", c.hide && `hide-${c.hide}`, `col-${c.id}`].filter(Boolean).join(" ");
  }
}

/** Sort helpers. */
export const byText = <T>(f: (x: T) => string) => (a: T, b: T) => f(a).localeCompare(f(b), undefined, { numeric: true, sensitivity: "base" });
export const byNum = <T>(f: (x: T) => number | null | undefined) => (a: T, b: T) => (f(a) ?? -Infinity) - (f(b) ?? -Infinity);
