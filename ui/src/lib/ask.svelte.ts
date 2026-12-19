// Asks before anything that cancels, removes or throws work away.
export const ask = $state({ open: false, title: "", body: "", ok: "", no: "", danger: true, resolve: (_: boolean) => {} });

export function confirmIt(o: { title: string; body?: string; ok: string; no?: string; danger?: boolean }): Promise<boolean> {
  ask.resolve(false); // a dialog still open counts as declined
  return new Promise((resolve) => Object.assign(ask, { body: "", no: "", danger: true, ...o, open: true, resolve }));
}
