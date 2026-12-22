export interface Playing { hash: string; name: string; /** Not all of it is here yet. */ partial: boolean }
/** The file in the player; one at a time. */
export const player = $state<{ file: Playing | null }>({ file: null });
export const play = (file: Playing) => { player.file = file; };
