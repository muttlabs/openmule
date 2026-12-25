<script lang="ts">
  import { get } from "../lib/api";
  import { bytes, duration, flag, rate } from "../lib/format";
  import { lang, t } from "../lib/i18n";
  import { app, poll } from "../lib/state.svelte";
  import type { Counters, Stats } from "../lib/types";

  const s = $derived(app.status);
  let stats = $state<Stats | null>(null);
  $effect(() => poll(async () => {
    try { stats = await get<Stats>("/stats"); } catch { /* shell shows it */ }
  }, 2000));

  let period = $state<"session" | "all">("session");
  const c = $derived(stats?.[period]);
  const since = $derived(stats ? new Date(stats.since * 1000).toLocaleDateString(lang, { dateStyle: "medium" }) : "");
  const ratio = $derived(c?.downloaded ? (c.uploaded / c.downloaded).toLocaleString(lang, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) : "–");
  const average = (n: number) => rate(c?.seconds ? n / c.seconds : 0);

  // As many points as each graph holds when full: the engine keeps 5 minutes, 1 hour and 24 hours.
  const GRAPHS = [["5 minutes", 300], ["1 hour", 240], ["24 hours", 288]] as const;
  let graph = $state(0);
  const W = 600, H = 120;
  const points = $derived(stats?.graphs[graph].points ?? []);
  const x = (i: number) => W - ((points.length - 1 - i) * W) / (GRAPHS[graph][1] - 1);
  const max = $derived(Math.max(1, ...points.flat()));
  const area = (k: 0 | 1) => points.length < 2 ? ""
    : `M${x(0).toFixed(1)},${H} L${points.map((p, i) => `${x(i).toFixed(1)},${(H - (p[k] / max) * (H - 6)).toFixed(1)}`).join(" L")} L${W},${H} Z`;

  // The moment under the pointer.
  let at = $state<number | null>(null);
  function hover(e: PointerEvent) {
    const r = (e.currentTarget as Element).getBoundingClientRect();
    const i = Math.round(points.length - 1 - (1 - (e.clientX - r.left) / r.width) * (GRAPHS[graph][1] - 1));
    at = i >= 0 && i < points.length ? i : null;
  }
  const seen = $derived(at !== null && at < points.length ? points[at] : null);
  const when = $derived(new Date(Date.now() - (points.length - 1 - (at ?? 0)) * (stats?.graphs[graph].every ?? 1) * 1000)
    .toLocaleTimeString(lang, { hour: "2-digit", minute: "2-digit" }));

  const regions = new Intl.DisplayNames([lang], { type: "region" });
  function top(by: Counters["clients"] | undefined): [string, number, number][] {
    const all = Object.entries(by ?? {}).map(([k, [d, u]]): [string, number, number] => [k, d, u]).sort((a, b) => b[1] + b[2] - a[1] - a[2]);
    if (all.length <= 9) return all;
    return [...all.slice(0, 8), all.slice(8).reduce((o, v) => [o[0], o[1] + v[1], o[2] + v[2]], ["", 0, 0] as [string, number, number])];
  }
</script>

{#snippet breakdown(title: string, by: Counters["clients"] | undefined, name: (k: string) => string, none: string)}
  {@const rows = top(by)}
  {@const most = Math.max(1, ...rows.map((r) => r[1] + r[2]))}
  <div class="panel">
    <h2>{title}</h2>
    {#each rows as [k, d, u] (k)}
      <div class="split">
        <span class="t">{k ? name(k) : t("Others")}</span>
        <span class="num">↓ {bytes(d)}</span><span class="num">↑ {bytes(u)}</span>
        <span class="bar" aria-hidden="true"><i style:width="{(d / most) * 100}%"></i><i class="up" style:width="{(u / most) * 100}%"></i></span>
      </div>
    {:else}<p class="muted" style="margin:0">{none}</p>{/each}
  </div>
{/snippet}

<main class="content">
  <section class="pane">
    <div class="pagehead"><div><h1>{t("Statistics")}</h1></div>
      <div class="actions chips">
        <button class="chip" class:on={period === "session"} aria-pressed={period === "session"} onclick={() => (period = "session")}>{t("Since openmule started")}</button>
        <button class="chip" class:on={period === "all"} aria-pressed={period === "all"} onclick={() => (period = "all")}>{t("Since {date}", { date: since })}</button>
      </div>
    </div>
    <div class="stats">
      <div class="panel stat"><small>{t("Downloaded")}</small><div class="big-num">{bytes(c?.downloaded ?? 0)}</div></div>
      <div class="panel stat"><small>{t("Uploaded")}</small><div class="big-num">{bytes(c?.uploaded ?? 0)}</div></div>
      <div class="panel stat"><small>{t("Share ratio")}</small><div class="big-num">{ratio}</div></div>
      <div class="panel stat"><small>{t("Finished downloads")}</small><div class="big-num">{(c?.completed ?? 0).toLocaleString(lang)}</div></div>
      <div class="panel stat"><small>{t("Time running")}</small><div class="big-num small">{duration(c?.seconds ?? 0)}</div></div>
      <div class="panel stat"><small>{t("Average speed")}</small><div class="big-num small">↓ {average(c?.downloaded ?? 0)}<br />↑ {average(c?.uploaded ?? 0)}</div></div>
      <div class="panel stat"><small>{t("Top speed")}</small><div class="big-num small">↓ {rate(c?.peak_down ?? 0)}<br />↑ {rate(c?.peak_up ?? 0)}</div></div>
      <div class="panel stat"><small>{t("Connections")}</small><div class="big-num">{s?.connections ?? 0}</div></div>
    </div>
    <div class="panel">
      <div class="row" style="flex-wrap:wrap"><h2 style="margin:0">{t("Transfer rate")}</h2>
        <div class="chips">
          {#each GRAPHS as [label], i (label)}<button class="chip" class:on={graph === i} aria-pressed={graph === i} onclick={() => { graph = i; at = null; }}>{t(label)}</button>{/each}
        </div>
        <div class="legend" style="margin-inline-start:auto">
          {#if seen}<b>{when}</b>{/if}
          <span style="--c:var(--ed2k)">↓ {rate(seen ? seen[0] : (s?.download_rate ?? 0))}</span>
          <span style="--c:var(--kad)">↑ {rate(seen ? seen[1] : (s?.upload_rate ?? 0))}</span>
          <b>{t("peak {rate}", { rate: rate(max > 1 ? max : 0) })}</b>
        </div>
      </div>
      <svg class="spark tall" viewBox="0 0 {W} {H}" preserveAspectRatio="none" role="img" aria-label={t("Transfer rate")}
        onpointermove={hover} onpointerleave={() => (at = null)}>
        <path class="down" d={area(0)} stroke-width="1.5" vector-effect="non-scaling-stroke" />
        <path class="up" d={area(1)} stroke-width="1.5" vector-effect="non-scaling-stroke" />
        {#if at !== null}<path class="at" d="M{x(at)},0 V{H}" vector-effect="non-scaling-stroke" />{/if}
      </svg>
    </div>
    <div class="grid" style="grid-template-columns:repeat(auto-fit,minmax(280px,1fr))">
      {@render breakdown(t("Other people's programs"), c?.clients, (k) => k, t("Nothing transferred yet."))}
      {@render breakdown(t("Countries"), c?.countries, (k) => `${flag(k)} ${regions.of(k) ?? k}`,
        t(c?.downloaded || c?.uploaded ? "Unknown. It needs “Show where people are from”, in Settings." : "Nothing transferred yet."))}
    </div>
  </section>
</main>
