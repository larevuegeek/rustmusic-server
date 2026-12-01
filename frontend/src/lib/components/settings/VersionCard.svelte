<script lang="ts">
  // Pied de la navigation des réglages : version et mises à jour (0.4). Un onglet ne se
  // met pas à jour lui-même : un administrateur vérifie la dernière version publiée du serveur.
  import { page } from "$app/state";
  import { t } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import { APP_VERSION } from "$lib/config/whatsNew";

  type Update = { current: string; latest: string | null; available: boolean; url: string | null };

  const admin = $derived(page.data.me?.user.role === "admin");
  let update = $state<Update | null>(null);
  let checking = $state(false);
  let failed = $state(false);

  async function check() {
    checking = true;
    const { result } = await sendJson<Update>("/api/admin/server/update");
    checking = false;
    update = result?.data ?? null;
    failed = !update;
  }

  const statut = $derived(
    checking
      ? $t("settings.update_checking")
      : failed
        ? $t("server.settings_update_error")
        : update
          ? update.available
            ? $t("server.settings_update_available", { version: update.latest ?? "" })
            : $t("server.settings_update_uptodate", { version: update.current })
          : $t("server.settings_web_version"),
  );
  const disponible = $derived(!!update?.available && !!update.url);
</script>

<div class="mt-auto flex items-center gap-2.5 p-3 rounded-xl bg-(--rg-ver) border border-(--rg-verbd)">
  <div class="flex-1 min-w-0 leading-[1.25]">
    <p class="text-[13px] font-semibold text-(--rg-tx) truncate">RustMusic Server {update?.current ?? APP_VERSION} {$t("settings.beta")}</p>
    <p class="text-xs truncate {disponible ? 'text-(--rg-gtx)' : 'text-(--rg-mu)'}" title={statut}>{statut}</p>
  </div>
  {#if admin}
    {#if disponible}
      <a
        href={update?.url}
        target="_blank"
        rel="noopener"
        class="shrink-0 h-7.5 px-2.5 flex items-center rounded-lg text-xs font-semibold transition-colors bg-(--rg-g) text-white dark:text-(--rg-on-g) hover:brightness-110"
      >
        {$t("server.settings_update_see")}
      </a>
    {:else}
      <button
        type="button"
        class="shrink-0 h-7.5 px-2.5 rounded-lg text-xs font-semibold cursor-pointer transition-colors disabled:opacity-50 disabled:cursor-default
               bg-(--rg-s2) text-(--rg-tx2) hover:text-(--rg-tx)"
        disabled={checking}
        onclick={check}
      >
        {$t("settings.update_check")}
      </button>
    {/if}
  {/if}
</div>
