<script lang="ts">
  import { t } from "../lib/i18n";
  import { conn } from "../lib/api";
  import Logo from "../lib/Logo.svelte";
  import { app, start } from "../lib/state.svelte";

  let { offline = false, done = () => {} }: { offline?: boolean; done?: () => void } = $props();
  let url = $state(conn.url);
  let token = $state(conn.token);
  let name = $state("");
  const saved = conn.saved;

  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (name.trim()) conn.remember({ name: name.trim(), url: url.trim(), token: token.trim() });
    conn.save(url.trim(), token.trim());
    done();
    start();
  }
</script>

<div class="login">
  <form class="panel" onsubmit={submit}>
    <div class="brand"><Logo /><b>openmule</b></div>
    {#if offline}
      <p class="muted" style="margin:0">{t("Cannot reach openmule at {url}. Check that it is running, or connect to another one.", { url: conn.url || location.origin })}</p>
    {:else if app.authorized !== false}
      <p class="muted" style="margin:0">{t("Connect to an openmule on this computer or elsewhere.")}</p>
    {:else}
      <p class="muted" style="margin:0">{t("This openmule needs an access token. Find it in its openmule.toml (api_token) or in its log on first start.")}</p>
    {/if}
    {#if saved.length}
      <div class="chips" aria-label={t("Saved connections")}>
        {#each saved as c (c.name)}<button type="button" class="chip" class:on={c.url === conn.url} onclick={() => conn.use(c)}>{c.name}</button>{/each}
      </div>
    {/if}
    <label class="field"><span>{t("Address")}</span>
      <input class="input" bind:value={url} placeholder={t("Same as this page (e.g. http://nas.local:4680)")} />
      <small>{t("Leave empty to use this page's address.")}</small>
    </label>
    <label class="field"><span>{t("Access token")}</span>
      <input class="input" type="password" bind:value={token} autocomplete="current-password" />
    </label>
    <label class="field"><span>{t("Remember as (optional)")}</span>
      <input class="input" bind:value={name} placeholder={t("e.g. NAS")} />
    </label>
    <button class="btn primary" type="submit">{t("Connect")}</button>
  </form>
</div>
