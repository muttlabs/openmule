// Feeds a <video> with the server's converted stream through Media Source Extensions, so
// the seek bar works although the file is made on the fly.
import { mediaUrl } from "./api";
import { t } from "./i18n";

type MS = typeof MediaSource;
/** iPhones only have the managed kind. */
const Source: MS | undefined = (window as { ManagedMediaSource?: MS }).ManagedMediaSource ?? window.MediaSource;
export const streams = (type: string) => !!Source?.isTypeSupported(type);

/** The server stamps everything one second late (see `ffmpeg_args`). */
const LATE = 1;
const AHEAD = 60;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Plays from `at`; `failed` gets the server's message, or "" if there is none. Returns a stop function. */
export function feed(el: HTMLVideoElement, o: { hash: string; type: string; copy: string; audio: number; duration: number | null; at: number },
  failed: (message: string) => void): () => void {
  const ms = new Source!();
  const url = URL.createObjectURL(ms);
  let run = new AbortController();
  let from = o.at;
  let sb: SourceBuffer;

  const settled = () => new Promise<void>((r) => sb.updating ? sb.addEventListener("updateend", () => r(), { once: true }) : r());
  const has = (at: number) => {
    for (let i = 0; i < el.buffered.length; i++) if (el.buffered.start(i) <= at && at < el.buffered.end(i)) return el.buffered.end(i) - at;
    return 0;
  };
  // Pieces arrive in order: with nothing at this moment but something later, this moment is not coming.
  const skipHole = () => {
    if (has(el.currentTime)) return;
    for (let i = 0; i < el.buffered.length; i++) {
      if (el.buffered.start(i) > el.currentTime) { el.currentTime = el.buffered.start(i) + 0.01; return; }
    }
  };

  async function pull(at: number) {
    run.abort();
    const mine = run = new AbortController();
    const gone = () => mine.signal.aborted;
    from = at;
    try {
      await settled();
      if (gone()) return;
      if (ms.readyState === "open") sb.abort();
      sb.remove(0, Infinity);
      await settled();
      if (gone()) return;
      if (o.duration) ms.duration = o.duration;
      const res = await fetch(mediaUrl(`/media/${o.hash}/stream`, { start: at, audio: o.audio, copy: o.copy }), { signal: mine.signal });
      if (!res.ok) return failed((await res.json().catch(() => null))?.error ?? "");
      const reader = res.body!.getReader();
      let any = false;
      for (;;) {
        while (has(el.currentTime) > AHEAD && !gone()) await sleep(500);
        const { done, value } = await reader.read();
        if (gone()) return;
        if (done) break;
        any = true;
        for (;;) {
          try { sb.appendBuffer(value); break; } catch (e) {
            if ((e as Error).name !== "QuotaExceededError") throw e;
            // Full: drop what was already watched and wait for room.
            if (el.currentTime > 15) { sb.remove(0, el.currentTime - 10); await settled(); }
            await sleep(1000);
            if (gone()) return;
          }
        }
        await settled();
        if (gone()) return;
        skipHole();
      }
      if (!any) return failed("");
      if (ms.readyState === "open") ms.endOfStream();
    } catch {
      if (!gone()) failed(el.error ? "" : t("Cannot reach openmule. Is it running?"));
    }
  }

  // Dragging the bar asks for many places: only the last one is fetched.
  let timer = 0;
  const seeking = () => {
    clearTimeout(timer);
    timer = window.setTimeout(() => {
      const at = el.currentTime;
      if (sb && at !== from && !has(at)) pull(at);
    }, 250);
  };
  ms.addEventListener("sourceopen", () => {
    if (sb) return;
    sb = ms.addSourceBuffer(o.type);
    sb.timestampOffset = -LATE;
    if (o.duration) ms.duration = o.duration;
    el.currentTime = o.at;
    pull(o.at);
  });
  el.addEventListener("seeking", seeking);
  el.disableRemotePlayback = true; // the managed kind does not open without this
  el.src = url;
  return () => {
    clearTimeout(timer);
    run.abort();
    el.removeEventListener("seeking", seeking);
    URL.revokeObjectURL(url);
  };
}
