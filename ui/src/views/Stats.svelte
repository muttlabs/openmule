<script lang="ts">
  import { lang, t } from "../lib/i18n";
  import { bytes, rate } from "../lib/format";
  import { app } from "../lib/state.svelte";

  const s = $derived(app.status);
  const W = 600, H = 90;

  // Area paths for the last two minutes of rates.
  const paths = $derived.by(() => {
    const h = app.history;
    const max = Math.max(1, ...h.map((p) => Math.max(p.down, p.up)));
    const line = (k: "down" | "up") => {
      if (h.length < 2) return "";
      const pts = h.map((p, i) => `${((i / (h.length - 1)) * W).toFixed(1)},${(H - (p[k] / max) * (H - 6)).toFixed(1)}`);
      return `M0,${H} L${pts.join(" L")} L${W},${H} Z`;
    };
    return { down: line("down"), up: line("up"), max };
  });

  const ratio = $derived(s && s.downloaded_total > 0 ? (s.uploaded_total / s.downloaded_total).toLocaleString(lang, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) : "–");
</script>

<main class="content">
  <section class="pane">
    <div class="pagehead"><div><h1>{t("Statistics")}</h1><p>{t("Since openmule started (totals) and the last two minutes (chart).")}</p></div></div>
    <div class="stats">
      <div class="panel stat"><small>{t("Downloading")}</small><div class="big-num">{rate(s?.download_rate ?? 0)}</div></div>
      <div class="panel stat"><small>{t("Uploading")}</small><div class="big-num">{rate(s?.upload_rate ?? 0)}</div></div>
      <div class="panel stat"><small>{t("Downloaded")}</small><div class="big-num">{bytes(s?.downloaded_total ?? 0)}</div></div>
      <div class="panel stat"><small>{t("Uploaded")}</small><div class="big-num">{bytes(s?.uploaded_total ?? 0)}</div></div>
      <div class="panel stat"><small>{t("Share ratio")}</small><div class="big-num">{ratio}</div></div>
      <div class="panel stat"><small>{t("Connections")}</small><div class="big-num">{s?.connections ?? 0}</div></div>
    </div>
    <div class="panel">
      <div class="row"><h2 style="margin:0">{t("Transfer rate")}</h2>
        <div class="legend" style="margin-left:auto"><span style="--c:var(--ed2k)">{t("Downloading")}</span><span style="--c:var(--kad)">{t("Uploading")}</span><span>{t("peak {rate}", { rate: rate(paths.max) })}</span></div>
      </div>
      <svg class="spark" viewBox="0 0 {W} {H}" preserveAspectRatio="none" role="img" aria-label={t("Transfer rate over the last two minutes")}>
        <path class="down" d={paths.down} stroke-width="1.5" vector-effect="non-scaling-stroke" />
        <path class="up" d={paths.up} stroke-width="1.5" vector-effect="non-scaling-stroke" />
      </svg>
    </div>
  </section>
</main>
