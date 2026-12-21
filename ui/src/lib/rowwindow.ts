/** Which rows of a long table to render: those on screen plus a margin, with the
 * space of the others kept by spacers. Short tables render whole. */
export function rowWindow(n: number, top: number, height: number, rowH: number, over = 20, min = 200) {
  if (n <= min) return { start: 0, end: n, before: 0, after: 0 };
  const h = Math.max(rowH, 1);
  const start = Math.min(n, Math.max(0, Math.floor(top / h) - over));
  const end = Math.min(n, Math.max(start, Math.ceil((top + height) / h) + over));
  return { start, end, before: start * h, after: (n - end) * h };
}
