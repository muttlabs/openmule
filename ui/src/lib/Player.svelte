<script lang="ts">
  import { conn, get, mediaUrl } from "./api";
  import { feed, streams } from "./feed";
  import { save } from "./files";
  import { t } from "./i18n";
  import Icon from "./Icon.svelte";
  import { follows, kindOf, playable, position, setPosition, siblings, trackName, ways, type MediaInfo, type Step } from "./player";
  import Preview from "./Preview.svelte";
  import { player, type Playing } from "./playing.svelte";
  import type { SharedFile } from "./types";

  let dlg: HTMLDialogElement;
  let el: HTMLVideoElement;
  let info = $state<MediaInfo | null>(null);
  let of = $state(""); // the file `info` is about
  let error = $state("");
  let track = $state(0);
  let queue = $state<SharedFile[]>([]);
  let steps: Step[] = [];
  let stop = () => {};
  const file = $derived(player.file);
  const kind = $derived(file && kindOf(file.name));
  const plays = $derived(kind === "video" || kind === "audio");
  const cantPlay = $derived(info && !info.convert
    ? t("This browser can't play it. Install ffmpeg on the machine running openmule to play more formats.")
    : t("This file can't be played."));

  $effect(() => {
    if (file && !dlg.open) dlg.showModal();
    else if (!file && dlg.open) dlg.close();
  });
  $effect(() => {
    const f = file;
    if (!f) return;
    info = null; error = ""; track = 0;
    if (!f.partial) get<SharedFile[]>("/library").then((l) => { if (player.file === f) queue = siblings(l, f.hash); }, () => {});
    else queue = [];
    if (!playable(f.name)) return;
    open(f);
    return () => { keep(f); reset(); };
  });

  const here = $derived(queue.findIndex((f) => f.hash === file?.hash));
  const jump = (f?: SharedFile) => { if (f) player.file = { hash: f.hash, name: f.name, partial: false }; };
  function ended() {
    const next = queue[here + 1];
    if (file) setPosition(file.hash, 0, 0);
    if (next && file && (kind === "audio" || follows(file.name, next.name))) jump(next);
  }

  let kept = 0;
  function keep(f: Playing) {
    kept = Date.now();
    const duration = info?.duration ?? el.duration;
    if (el.readyState && duration > 0) setPosition(f.hash, el.currentTime, duration);
  }

  function reset() {
    stop();
    stop = () => {};
    el.removeAttribute("src");
    el.load();
  }

  async function open(f: Playing) {
    try {
      const i = await get<MediaInfo>(`/media/${f.hash}/info`);
      if (player.file !== f) return;
      info = i; of = f.hash;
      steps = ways(i, (type) => el.canPlayType(type) !== "", streams);
      start(position(f.hash));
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

  const close = () => (player.file = null);
</script>

<dialog bind:this={dlg} class="player" aria-labelledby="player-title" onclose={() => !dlg.open && close()} onclick={(e) => e.target === dlg && close()}>
  <div class="row">
    <h2 id="player-title" title={file?.name}>{file?.name}</h2>
    <button class="icon-btn close" aria-label={t("Close")} onclick={close}><Icon name="close" /></button>
  </div>
  <!-- svelte-ignore a11y_media_has_caption -->
  <video bind:this={el} controls playsinline class:sound={kind === "audio" || (info?.convert && !info.video)} hidden={!!error || !plays}
    crossorigin={conn.url ? "anonymous" : undefined} onended={ended}
    ontimeupdate={() => { if (file && Date.now() - kept > 5000) keep(file); }}
    onerror={() => el.getAttribute("src") && next()}>
    {#each (of === file?.hash && info?.subtitles) || [] as s, n (`${file?.hash}${n}`)}
      <track kind="subtitles" label={trackName(s, n)} srclang={s.language ?? undefined}
        src={mediaUrl(`/media/${file?.hash}/subtitles`, s.file ? { file: s.file } : { track: s.track! })} />
    {/each}
  </video>
  {#if file && kind && !plays}{#key file.hash}<Preview hash={file.hash} name={file.name} {kind} />{/key}{/if}
  {#if error}<p class="failed" role="alert">{error}</p>{/if}
  <div class="row foot">
    {#if plays && !info && !error}<span class="muted" role="status">{t("Preparing…")}</span>
    {:else if file?.partial && !error}<span class="muted">{t("Still downloading: what is missing is skipped.")}</span>{/if}
    <span class="grow"></span>
    {#if !error && (info?.audio?.length ?? 0) > 1}
      <select class="input" aria-label={t("Audio track")} value={track} onchange={(e) => pickTrack(Number(e.currentTarget.value))}>
        {#each info!.audio! as a, n (n)}<option value={n}>{trackName(a, n)}</option>{/each}
      </select>
    {/if}
    {#if queue.length > 1}
      <button class="btn small" disabled={here < 1} onclick={() => jump(queue[here - 1])}>{t("Previous")}</button>
      <button class="btn small" disabled={here < 0 || here === queue.length - 1} title={queue[here + 1]?.name} onclick={() => jump(queue[here + 1])}>{t("Next")}</button>
    {/if}
    {#if file && !file.partial}<button class="btn small" onclick={() => save([file])}><Icon name="down" />{t("Save to this device")}</button>{/if}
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
  .foot select { width: auto; max-width: 260px; }
</style>
