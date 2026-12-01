<script lang="ts">
  // Rangée d'onglets du haut (0.4) : l'accueil, puis les sections retenues dans Apparence
  // (`library_tabs`). Affichée quand `library_tabs_position` vaut « En haut » ou « Les deux ».
  // Sans bibliothèque, Playlists seule (elle n'en dépend pas).
  import Icon from "@iconify/svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";

  import { t } from "$lib/i18n/i18n";
  import { ongletCourant, rememberTab, tabLink, type LibraryTabKey } from "$lib/config/libraryTabs";
  import { readTabs, resolveTabs } from "$lib/config/libraryLayout";
  import { settingsStore } from "$lib/stores/settings/settings.store";
  import { sidebarOpen } from "$lib/stores/ui/sidebar.store";

  let { libraryId }: { libraryId: number | null } = $props();

  const accueil = $derived(page.url.pathname === "/account");
  const courant = $derived(ongletCourant(page.url.pathname));
  // La section ouverte reste visible même décochée : la rangée dit où l'on est.
  const tabs = $derived(resolveTabs(readTabs($settingsStore.library_tabs), courant).filter((o) => libraryId != null || o.key === "playlists"));

  function navigateTab(key: LibraryTabKey) {
    if (libraryId != null) rememberTab(libraryId, key);
    goto(libraryId == null ? "/playlists" : tabLink(libraryId, key));
    // Sur mobile, le tiroir recouvre la page.
    sidebarOpen.set(false);
  }

  const onglet = "relative shrink-0 flex items-center gap-1.5 md:gap-2 px-3 md:px-4 py-1.5 md:py-2 rounded-full text-xs md:text-sm font-medium transition-colors duration-200 cursor-pointer whitespace-nowrap";
  const actif = "bg-(--rg-gbg) text-(--rg-gtx) shadow-[0_0_0_1px_var(--rg-gbd)]";
  const inactif = "text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2)";
</script>

<!-- Marge de 2 px : le défilement coupait le liseré de l'onglet actif au bord gauche. -->
<nav class="flex items-center gap-1 md:gap-2 overflow-x-auto scrollbar-none min-w-0 p-0.5" aria-label={$t("nav.library")}>
  <!-- L'accueil d'abord : en mode « En haut », la barre latérale n'a plus de tuiles. -->
  <button type="button" onclick={() => { goto("/account"); sidebarOpen.set(false); }} class="{onglet} {accueil ? actif : inactif}" aria-current={accueil ? "page" : undefined}>
    <Icon icon="material-symbols:home-outline-rounded" width={14} />
    <span class="hidden sm:inline">{$t("nav.home")}</span>
  </button>
  {#if tabs.length > 0}<span class="shrink-0 w-px h-4 bg-(--rg-bd2)" aria-hidden="true"></span>{/if}
  {#each tabs as tab (tab.key)}
    <button
      type="button"
      onclick={() => navigateTab(tab.key)}
      class="{onglet} {courant === tab.key ? actif : inactif}"
      aria-current={courant === tab.key ? "page" : undefined}
      title={$t(tab.labelKey)}
    >
      <Icon icon={tab.icon} width={14} />
      <span class="hidden sm:inline">{$t(tab.labelKey)}</span>
    </button>
  {/each}
</nav>
