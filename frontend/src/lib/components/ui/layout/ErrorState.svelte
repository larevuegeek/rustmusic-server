<script lang="ts">
  // Page d'erreur (+error.svelte) : introuvable (404) ou serveur indisponible.
  // Le message vient du `error()` des loaders, déjà traduit ; une adresse
  // inconnue (404 de SvelteKit, message anglais) prend le libellé de la langue.
  import Icon from "@iconify/svelte";
  import { page } from "$app/state";
  import { invalidateAll } from "$app/navigation";

  import { t } from "$lib/i18n/i18n";
  import Button from "$lib/components/ui/button/Button.svelte";

  const status = $derived(page.status);
  const introuvable = $derived(status === 404);
  const titre = $derived(introuvable ? $t("server.error_not_found") : $t("server.error_title"));

  // Les messages bruts de SvelteKit (« Not Found », « Internal Error ») ne s'affichent pas tels quels.
  const BRUTS = ["Not Found", "Internal Error"];
  const message = $derived.by(() => {
    const brut = page.error?.message ?? "";
    if (brut && !BRUTS.includes(brut)) return brut;
    return introuvable ? $t("server.error_not_found_desc") : $t("server.error_unavailable_desc");
  });

  let nouvelEssai = $state(false);
  async function reessayer() {
    nouvelEssai = true;
    await invalidateAll();
    nouvelEssai = false;
  }
</script>

<svelte:head><title>{titre}</title></svelte:head>

<div class="flex-1 flex items-center justify-center p-6 bg-(--rg-bg) text-(--rg-tx)">
  <div class="w-full max-w-md flex flex-col items-center text-center gap-4 p-8 rounded-2xl border border-(--rg-bd) bg-(--rg-carte)
              shadow-[0_12px_40px_rgba(0,0,0,0.06)] dark:shadow-[0_12px_40px_rgba(0,0,0,0.4)]">
    <span class="w-14 h-14 rounded-full flex items-center justify-center bg-(--rg-gbg) text-(--rg-gtx)">
      <Icon icon={introuvable ? "material-symbols:search-off-rounded" : status === 503 ? "material-symbols:wifi-off-rounded" : "material-symbols:error-outline-rounded"} width="28" />
    </span>
    <div class="flex flex-col gap-1.5">
      <p class="font-mono text-xs tabular-nums text-(--rg-mu2)">{status}</p>
      <h1 class="text-xl font-bold tracking-tight">{titre}</h1>
      <p class="text-sm text-(--rg-mu)">{message}</p>
    </div>
    <div class="flex flex-wrap items-center justify-center gap-2 mt-2">
      {#if !introuvable}
        <Button label={$t("server.error_retry")} icon="material-symbols:refresh-rounded" loading={nouvelEssai} onclick={reessayer} />
      {/if}
      <Button label={$t("server.error_home")} icon="material-symbols:home-outline-rounded" variant={introuvable ? "primary" : "ghost"}
              onclick={() => (location.href = "/")} />
    </div>
  </div>
</div>
