<script lang="ts">
  import { t } from "../lib/i18n";
  import { conn } from "../lib/api";
  import Logo from "../lib/Logo.svelte";
  import { start } from "../lib/state.svelte";

  let { offline = false }: { offline?: boolean } = $props();
  let url = $state(conn.url);
  let token = $state(conn.token);

  function submit(e: SubmitEvent) {
    e.preventDefault();
    conn.save(url.trim(), token.trim());
    start();
  }
</script>

<div class="login">
  <form class="panel" onsubmit={submit}>
    <div class="brand"><Logo /><b>openmule</b></div>
    {#if offline}
      <p class="muted" style="margin:0">{t("Cannot reach openmule at {url}. Check that it is running, or connect to another one.", { url: conn.url || location.origin })}</p>
    {:else}
      <p class="muted" style="margin:0">{t("This openmule needs an access token. Find it in its openmule.toml (api_token) or in its log on first start.")}</p>
    {/if}
    <label class="field"><span>{t("Address")}</span>
      <input class="input" bind:value={url} placeholder={t("Same as this page (e.g. http://nas.local:4680)")} />
      <small>{t("Leave empty to use this page's address.")}</small>
    </label>
    <label class="field"><span>{t("Access token")}</span>
      <input class="input" type="password" bind:value={token} autocomplete="current-password" />
    </label>
    <button class="btn primary" type="submit">{t("Connect")}</button>
  </form>
</div>
