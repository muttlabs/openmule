<script lang="ts">
  // Pictures and technical details of a video or song: the quickest way to spot a fake.
  import { get, mediaUrl } from "./api";
  import { duration } from "./format";
  import { t } from "./i18n";
  import { trackName, type MediaInfo } from "./player";

  let { hash, partial = false }: { hash: string; partial?: boolean } = $props();
  let info = $state<MediaInfo | null>(null);
  let broken = $state<number[]>([]);

  $effect(() => {
    // Looking inside starts a program: not for every row passed on the way.
    const timer = setTimeout(() => get<MediaInfo>(`/media/${hash}/info`).then((i) => { info = i; }, () => {}), 400);
    return () => clearTimeout(timer);
  });

  const CODEC: Record<string, string> = { h264: "H.264", hevc: "H.265", mpeg4: "MPEG-4 (XviD, DivX)", av1: "AV1", vp9: "VP9", eac3: "E-AC-3", ac3: "AC-3" };
  const codec = (c: string) => CODEC[c] ?? c.toUpperCase();
  const CHANNELS: Record<number, string> = { 1: "mono", 2: "stereo", 6: "5.1", 8: "7.1" };
  const line = $derived(info && [
    info.video?.width && `${info.video.width}×${info.video.height}`,
    info.video && codec(info.video.codec),
    info.duration && duration(info.duration),
    info.bitrate && `${Math.round(info.bitrate / 1000).toLocaleString()} kbit/s`,
  ].filter(Boolean).join(" · "));
  // An unfinished file has its beginning first, if anything.
  const frames = $derived(info?.video && info.duration ? (partial ? [0.02] : [0.1, 0.35, 0.6, 0.85]).map((p) => Math.floor(info!.duration! * p)) : []);
</script>

{#if info && (line || info.audio?.length)}
  <div class="section inside">
    {#if frames.length}
      <div class="frames">{#each frames.filter((at) => !broken.includes(at)) as at (`${hash}${at}`)}
        <img src={mediaUrl(`/media/${hash}/frame`, { at })} alt="" onerror={() => broken.push(at)} />
      {/each}</div>
    {/if}
    <p>{line}</p>
    {#if info.audio?.length}<p><span class="muted">{t("Audio")}:</span> {info.audio.map((a, n) =>
      [trackName(a, n, info!.audio!.length > 1), codec(a.codec), a.channels && (CHANNELS[a.channels] ?? a.channels)].filter(Boolean).join(" ")).join(", ")}</p>{/if}
    {#if info.subtitles?.length}<p><span class="muted">{t("Subtitles")}:</span> {info.subtitles.map((s, n) => trackName(s, n)).join(", ")}</p>{/if}
  </div>
{/if}

<style>
  .inside { font-size: 12.5px; }
  p { margin: 4px 0 0; overflow-wrap: anywhere; }
  .frames { display: grid; grid-template-columns: repeat(auto-fill, minmax(130px, 1fr)); gap: 6px; max-width: 580px; margin-bottom: 8px; }
  img { width: 100%; aspect-ratio: 16 / 9; object-fit: contain; border-radius: 6px; background: #000; }
</style>
