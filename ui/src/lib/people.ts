// What can be done with another user, wherever they show up.
import { post, put } from "./api";
import type { MenuItem } from "./menu.svelte";
import { act, app, go } from "./state.svelte";
import { t } from "./i18n";

/** A name to show for a user who may not have told theirs. */
export const called = (p: { user: string; nick: string }) => p.nick || `${p.user.slice(0, 8)}…`;

export function chatWith(user: string, nick: string) {
  app.chat = { user, nick };
  go("people");
}

export async function browse(user: string) {
  const r = await act(() => post<{ id: number }>(`/people/${user}/browse`));
  if (r) { app.openSearch = r.id; go("search"); }
}

export const addFriend = (user: string, nick = "", address = "") =>
  act(() => put(`/people/${user}/friend`, { nick: nick || undefined, address: address || undefined }), t("Friend added"));

export const userMenu = (user: string, nick: string): MenuItem[] => [
  { label: t("Send a message"), icon: "people", run: () => chatWith(user, nick) },
  { label: t("See their shared files"), icon: "folder", run: () => browse(user) },
  { label: t("Add as a friend"), icon: "plus", run: () => addFriend(user, nick) },
];
