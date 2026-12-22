// Asks before anything that cancels, removes or throws work away.
export const ask = $state({ open: false, title: "", body: "", ok: "", no: "", danger: true, text: null as string | null, resolve: (_: boolean) => {} });

export function confirmIt(o: { title: string; body?: string; ok: string; no?: string; danger?: boolean; text?: string }): Promise<boolean> {
  ask.resolve(false); // a dialog still open counts as declined
  return new Promise((resolve) => Object.assign(ask, { body: "", no: "", danger: true, text: null, ...o, open: true, resolve }));
}

/** Asks for a line of text, starting from `text`; null when declined. */
export async function askText(o: { title: string; text: string; ok: string }): Promise<string | null> {
  return (await confirmIt({ ...o, danger: false })) ? ask.text : null;
}
