<script lang="ts">
  import { tick, untrack } from "svelte";
  import { del, get, post, put } from "../lib/api";
  import { confirmIt } from "../lib/ask.svelte";
  import { copy } from "../lib/format";
  import Icon from "../lib/Icon.svelte";
  import { lang, t } from "../lib/i18n";
  import { menuAt, openMenu, type MenuItem } from "../lib/menu.svelte";
  import { myContact, parseContact } from "../lib/contact";
  import { addFriend, browse, called, chatWith } from "../lib/people";
  import { act, app, fail, poll, toast } from "../lib/state.svelte";
  import type { ChatView, FriendView, People } from "../lib/types";

  let people = $state<People>({ friends: [], chats: [] });
  let contact = $state("");
  let message = $state("");
  let list = $state<HTMLElement>();

  async function load() {
    try { people = await get<People>("/people"); } catch { /* shell shows it */ }
  }
  $effect(() => poll(load, 5000));
  $effect(() => { void app.tick; untrack(load); });

  const chat = $derived(people.chats.find((c) => c.user === app.chat?.user));
  const friend = $derived(people.friends.find((f) => f.user === app.chat?.user));
  const strangers = $derived(people.chats.filter((c) => !people.friends.some((f) => f.user === c.user)));
  const unread = (user: string) => people.chats.find((c) => c.user === user)?.unread ?? 0;
  const online = $derived((friend ?? chat)?.connected ?? false);

  // What is on screen counts as read; a hidden window reads nothing.
  $effect(() => {
    if (chat?.unread && !document.hidden) post(`/people/${chat.user}/chat`).catch(() => {});
  });
  $effect(() => {
    void chat?.lines.length; void app.chat?.user;
    tick().then(() => { if (list) list.scrollTop = list.scrollHeight; });
  });

  async function add(e: SubmitEvent) {
    e.preventDefault();
    const c = parseContact(contact);
    if (!c) return toast(t("Write a user hash (32 letters and digits), with the address after it if you know it."), true);
    if (await addFriend(c.user, "", c.address)) contact = "";
  }

  async function send(e: SubmitEvent) {
    e.preventDefault();
    const to = app.chat, text = message.trim();
    if (!to || !text) return;
    message = "";
    // Not sent: it goes back to the box, unless something else was written meanwhile.
    if (!(await act(() => post(`/people/${to.user}/messages`, { text }))) && !message) message = text;
  }

  async function remove(f: FriendView) {
    if (await confirmIt({ title: t("Remove {name} from your friends?", { name: called(f) }), ok: t("Remove") }))
      act(() => del(`/people/${f.user}/friend`));
  }
  function close(user: string) {
    if (app.chat?.user === user) app.chat = null;
    act(() => del(`/people/${user}/chat`));
  }

  const items = (p: FriendView | ChatView): MenuItem[] => {
    const f = people.friends.find((x) => x.user === p.user);
    return [
      { label: t("See their shared files"), icon: "folder", run: () => browse(p.user) },
      { label: t("Copy user hash"), icon: "copy", run: () => copy(p.user).then(() => toast(t("User hash copied")), fail) },
      ...(people.chats.some((c) => c.user === p.user) ? [{ label: t("Close the conversation"), icon: "close", run: () => close(p.user) }] : []),
      "-",
      ...(f ? [
        { label: t("Always give them an upload slot first"), checked: f.slot, run: () => act(() => put(`/people/${f.user}/friend`, { slot: !f.slot })) },
        { label: t("Remove"), icon: "trash", danger: true, run: () => remove(f) },
      ] : [{ label: t("Add as a friend"), icon: "plus", run: () => addFriend(p.user, p.nick) }]),
    ];
  };
  const when = (s: number) => new Date(s * 1000).toLocaleString(lang, { dateStyle: "short", timeStyle: "short" });
</script>

{#snippet person(p: FriendView | ChatView, sub: string)}
  <button class="person" aria-current={app.chat?.user === p.user ? "true" : undefined}
    onclick={() => chatWith(p.user, p.nick)} oncontextmenu={(e) => openMenu(e, items(p))}>
    <i class="dot" style:--c={p.connected ? "var(--kad)" : "var(--faint)"}></i>
    <span class="who"><b>{called(p)}</b><small>{sub}</small></span>
    {#if unread(p.user)}<span class="count" aria-label={t("{n} unread", { n: unread(p.user) })}>{unread(p.user)}</span>{/if}
  </button>
{/snippet}

<main class="content people" class:chatting={!!app.chat}>
  <aside aria-label={t("Friends")}>
    <form onsubmit={add}>
      <input class="input" bind:value={contact} placeholder={t("User hash and address")} aria-label={t("User hash and address")} title={t("For example: {example}", { example: "0123456789abcdef0123456789abcdef 1.2.3.4:4662" })} autocomplete="off" />
      <button class="btn" disabled={!contact.trim()}>{t("Add")}</button>
    </form>
    <h2>{t("Friends")}</h2>
    {#each people.friends as f (f.user)}
      {@render person(f, f.connected ? t("Connected") : f.last_seen ? t("Last seen: {time}", { time: when(f.last_seen) }) : t("Not seen yet"))}
    {:else}<p class="muted">{t("No friends yet. Add one here, or right-click somebody in the uploads or a download's sources.")}</p>{/each}
    {#if strangers.length}
      <h2>{t("Other conversations")}</h2>
      {#each strangers as c (c.user)}{@render person(c, c.connected ? t("Connected") : t("Not connected"))}{/each}
    {/if}
    {#if app.status}
      <button class="btn small mine" title={t("Send it to a friend, so they can add you.")}
        onclick={() => copy(myContact(app.status!)).then(() => toast(t("Your user hash and address were copied")), fail)}><Icon name="copy" />{t("Copy my user hash and address")}</button>
    {/if}
  </aside>
  {#if app.chat}
    {@const who = friend ?? chat ?? { ...app.chat, connected: false }}
    <section aria-label={t("Conversation with {name}", { name: called(who) })}>
      <header>
        <button class="icon-btn back" aria-label={t("Back")} onclick={() => (app.chat = null)}><Icon name="back" /></button>
        <h1>{called(who)}</h1><small class="muted">{t(online ? "Connected" : "Not connected")}</small>
        <span class="grow"></span>
        <button class="btn small" aria-haspopup="menu" onclick={(e) => menuAt(e.currentTarget, items(who as ChatView), true)}>{t("Options")}</button>
      </header>
      <div class="lines" bind:this={list} role="log">
        {#each chat?.lines ?? [] as l, i (i)}
          <div class="line {l.from}">
            <span dir="auto">{l.from === "note" ? t(l.text) : l.text}</span>
            {#if l.image}<img src="data:image/bmp;base64,{l.image}" alt={t("Letters to write")} />{/if}
            {#if l.from !== "note"}<time>{when(l.time)}</time>{/if}
          </div>
        {:else}<p class="muted">{t("Messages go straight to the other user, unencrypted, and are forgotten when openmule closes.")}</p>{/each}
      </div>
      <form onsubmit={send}>
        <input class="input" bind:value={message} maxlength="450" placeholder={t("Write a message")} aria-label={t("Write a message")} autocomplete="off" />
        <button class="btn primary" disabled={!message.trim()}>{t("Send")}</button>
      </form>
    </section>
  {:else}
    <section class="empty"><h3>{t("Friends and messages")}</h3><p>{t("Choose somebody to talk to. This works with other openmule, eMule and aMule users.")}</p></section>
  {/if}
</main>
