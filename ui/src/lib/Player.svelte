<script lang="ts">
  import { get, mediaUrl } from "./api";
  import { feed, streams } from "./feed";
  import { t, lang } from "./i18n";
  import Icon from "./Icon.svelte";
  import { ways, type MediaInfo, type Step } from "./player";
  import { player, type Playing } from "./playing.svelte";

  let dlg: HTMLDialogElement;
  let el: HTMLVideoElement;
  let info = $state<MediaInfo | null>(null);
  let error = $state("");
  let track = $state(0);
  let steps: Step[] = [];
  let stop = () => {};
  const file = $derived(player.file);
  const cantPlay = $derived(info && !info.convert
    ? t("This browser can't play it. Install ffmpeg on the machine running openmule to play more formats.")
    : t("This file can't be played."));

  $effect(() => {
    if (!file) return;
    dlg.showModal();
    open(file);
    return () => { reset(); if (dlg.open) dlg.close(); };
  });

  function reset() {
    stop();
    stop = () => {};
    el.removeAttribute("src");
    el.load();
  }

  async function open(f: Playing) {
    info = null; error = ""; track = 0;
    try {
      const i = await get<MediaInfo>(`/media/${f.hash}/info`);
      if (player.file !== f) return;
      info = i;
      steps = ways(i, (type) => el.canPlayType(type) !== "", streams);
      start(0);
    } catch (e) {
      if (player.file === f) error = (e as Error).message;
    }
  }

  function start(at: number) {
    const f = player.file!, s = steps[0];
    reset();
    if (!s) {
      error = f.partial ? t("Not enough of it has been downloaded yet. “In order, for preview” gets the beginning first.") : cantPlay;
      return;
    }
    error = "";
    if (s.file) {
      el.src = mediaUrl(`/media/${f.hash}`);
      el.currentTime = at;
    } else {
      stop = feed(el, { hash: f.hash, type: s.type, copy: s.copy, audio: track, duration: info?.duration ?? null, at }, (message) => {
        if (message) { reset(); error = t(message); } else next();
      });
    }
    el.play().catch(() => {}); // autoplay may be off: the button is there
  }

  /** This way failed: go on from the same moment with the next one. */
  function next() {
    const at = el.currentTime;
    steps = steps.slice(1);
    start(at);
  }

  function pickTrack(n: number) {
    const at = el.currentTime;
    track = n;
    // Browsers have no way to choose a track of the file itself.
    if (n) steps = steps.filter((s) => !s.file);
    start(at);
  }

  const names = new Intl.DisplayNames([lang], { type: "language" });
  function trackName(a: { language: string | null; title: string | null }, n: number): string {
    let l = "";
    try { if (a.language && a.language !== "und") l = names.of(a.language) ?? ""; } catch { /* not a language code */ }
    return [l, a.title].filter(Boolean).join(" · ") || t("Track {n}", { n: n + 1 });
  }
  const close = () => (player.file = null);
</script>

<dialog bind:this={dlg} class="player" aria-labelledby="player-title" onclose={close} onclick={(e) => e.target === dlg && close()}>
  <div class="row">
    <h2 id="player-title" title={file?.name}>{file?.name}</h2>
    <button class="icon-btn close" aria-label={t("Close")} onclick={close}><Icon name="close" /></button>
  </div>
  <!-- svelte-ignore a11y_media_has_caption -->
  <video bind:this={el} controls playsinline class:sound={info?.convert && !info.video} hidden={!!error}
    onerror={() => el.getAttribute("src") && next()}></video>
  {#if error}<p class="failed" role="alert">{error}</p>{/if}
  <div class="row foot">
    {#if !info && !error}<span class="muted" role="status">{t("Preparing…")}</span>
    {:else if file?.partial && !error}<span class="muted">{t("Still downloading: what is missing is skipped.")}</span>{/if}
    <span class="grow"></span>
    {#if !error && (info?.audio?.length ?? 0) > 1}
      <select class="input" aria-label={t("Audio track")} value={track} onchange={(e) => pickTrack(Number(e.currentTarget.value))}>
        {#each info!.audio! as a, n (n)}<option value={n}>{trackName(a, n)}</option>{/each}
      </select>
    {/if}
    {#if file && !file.partial}<a class="btn small" href={mediaUrl(`/media/${file.hash}`, { download: "" })} download={file.name}><Icon name="down" />{t("Save to this device")}</a>{/if}
  </div>
</dialog>

<style>
  .player { width: min(1100px, calc(100vw - 24px)); max-width: none; max-height: none; padding: 14px 16px; border: 1px solid var(--line); border-radius: 12px;
    background: var(--surface); color: var(--ink); box-shadow: 0 20px 50px rgba(0, 0, 0, .28); }
  .player::backdrop { background: rgba(5, 10, 20, .7); }
  .row { display: flex; align-items: center; gap: 10px; }
  h2 { flex: 1; min-width: 0; margin: 0; font: 600 15px/1.35 var(--font-ui); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  video { display: block; width: 100%; aspect-ratio: 16 / 9; max-height: calc(100dvh - 160px); margin: 12px 0; border-radius: 8px; background: #000; }
  video[hidden] { display: none; }
  video.sound { aspect-ratio: auto; height: 60px; }
  .failed { margin: 0; padding: 48px 16px; text-align: center; color: var(--muted); }
  .foot { font-size: 13px; flex-wrap: wrap; }
  .foot a { color: inherit; text-decoration: none; }
  .foot select { width: auto; max-width: 260px; }
</style>
