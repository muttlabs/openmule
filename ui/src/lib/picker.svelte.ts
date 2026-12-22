/** The dialog that picks a folder on openmule's machine. `roots`: only these and what is inside. */
export const picker = $state({ open: false, roots: null as string[] | null, resolve: (_: string | null) => {} });

export function pickServerFolder(roots: string[] | null = null): Promise<string | null> {
  picker.resolve(null);
  return new Promise((resolve) => Object.assign(picker, { open: true, roots, resolve }));
}
