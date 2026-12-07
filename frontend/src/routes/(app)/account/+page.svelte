<script lang="ts">
  // Accueil au design de RustMusic 0.4 : salutation, reprise, mix, playlists,
  // genres, ajouts récents et historique. Chaque bloc se masque et se déplace
  // (« Personnaliser », comme RustMusic 0.5.1).
  import Icon from "@iconify/svelte";
  import { goto } from "$app/navigation";
  import { t } from "$lib/i18n/i18n";
  import { player } from "$lib/stores/player/player.store";
  import { activeProfil } from "$lib/stores/profil/profil.store";
  import { recent } from "$lib/stores/recent/recent.store";
  import { settingsStore } from "$lib/stores/settings/settings.store";
  import { hiddenButtons } from "$lib/config/shownButtons";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import AddLibraryForm from "$lib/components/library/AddLibraryForm.svelte";
  import HomeHeader from "$lib/components/home/HomeHeader.svelte";
  import HomeResume from "$lib/components/home/HomeResume.svelte";
  import HomeWelcome from "$lib/components/home/HomeWelcome.svelte";
  import HomeMixes from "$lib/components/home/HomeMixes.svelte";
  import HomePlaylists from "$lib/components/home/HomePlaylists.svelte";
  import HomeGenres from "$lib/components/home/HomeGenres.svelte";
  import HomeRecentlyAdded from "$lib/components/home/HomeRecentlyAdded.svelte";
  import HomeRecents from "$lib/components/home/HomeRecents.svelte";
  import ToggleSwitch from "$lib/components/ui/input/ToggleSwitch.svelte";
  import { HOME_WIDGETS, hiddenWidgets, widgetOrder, type HomeWidget } from "$lib/config/homeWidgets";

  let { data } = $props();

  // Le profil écoute : c'est son nom qu'on salue, à défaut celui du compte
  const profil = $derived(data.me.profils.find((p) => p.id === $activeProfil) ?? data.me.profils[0]);
  const nom = $derived(profil?.name ?? data.me.user.display_name ?? data.me.user.username);

  // Ajouter des dossiers ouvre l'accès à des fichiers du serveur : administrateurs seulement
  const isAdmin = $derived(data.me.user.role === "admin");

  const libraryId = $derived(data.library?.id ?? null);
  // Aucune bibliothèque, ou une bibliothèque encore vide : accueil de bienvenue.
  const accueilVide = $derived(!data.library || (data.stats?.total_tracks ?? data.library.total_tracks) === 0);

  // `!== 'false'` : sans réglage, la section est visible.
  const montrerRecents = $derived($settingsStore.show_recent_in_home !== "false" && $recent.length > 0);

  // ─── Blocs de l'accueil : ordre, visibilité, mode personnalisation ───
  const ordre = $derived(widgetOrder($settingsStore.home_order));
  const masques = $derived(hiddenWidgets($settingsStore.home_hidden));
  const titres = Object.fromEntries(HOME_WIDGETS.map((w) => [w.cle, w.titre])) as Record<HomeWidget, string>;
  let edition = $state(false);
  // Boutons de l'en-tête masqués dans Apparence › Boutons affichés (#61)
  const boutonsMasques = $derived(hiddenButtons($settingsStore.hidden_buttons));

  /** « Récemment joués » garde son réglage d'apparence ; les autres blocs passent par `home_hidden`. */
  function visible(cle: HomeWidget): boolean {
    return cle === "recently_played" ? $settingsStore.show_recent_in_home !== "false" : !masques.includes(cle);
  }

  function afficher(cle: HomeWidget, on: boolean) {
    if (cle === "recently_played") return settingsStore.set("show_recent_in_home", on ? "true" : "false");
    const liste = on ? masques.filter((c) => c !== cle) : [...masques.filter((c) => c !== cle), cle];
    return settingsStore.set("home_hidden", JSON.stringify(liste));
  }

  /** Échange le bloc avec son voisin du dessus ou du dessous. */
  function deplacer(cle: HomeWidget, haut: boolean) {
    const liste = [...ordre];
    const i = liste.indexOf(cle);
    const j = haut ? i - 1 : i + 1;
    if (i < 0 || j < 0 || j >= liste.length) return;
    [liste[i], liste[j]] = [liste[j], liste[i]];
    return settingsStore.set("home_order", JSON.stringify(liste));
  }

  const fleche = `w-8 h-8 rounded-full flex items-center justify-center cursor-pointer transition-colors
                  text-(--rg-mu) hover:text-(--rg-tx) hover:bg-neutral-900/6 dark:hover:bg-white/10
                  disabled:opacity-35 disabled:cursor-not-allowed disabled:hover:bg-transparent`;

  // Le lecteur inscrit chaque morceau lancé dans l'historique : on le relit
  // un instant après, le temps que le serveur l'ait enregistré.
  const cheminCourant = $derived($player.queue[$player.index]?.path ?? null);
  $effect(() => {
    if (!cheminCourant) return;
    const timer = setTimeout(() => recent.refresh(), 1500);
    return () => clearTimeout(timer);
  });

  /** La boîte de dossier native de la 0.4 devient le formulaire du serveur. */
  function addMusic() {
    if (!isAdmin) return;
    if (libraryId) goto(`/library/${libraryId}/manage`);
    else popinStore.open($t("library.create_library"), AddLibraryForm, {}, { size: "lg", icon: "lucide:library" });
  }
</script>

<div class="home-maquette py-6 px-4 md:px-10 overflow-y-auto overscroll-contain scrollbar-app" style="height: calc(100vh - 250px);">
  <div class="@container w-full flex flex-col gap-10 pb-10">

    <div class="-mb-4">
      <HomeHeader {nom} {libraryId} stats={data.stats} onajouter={addMusic}
                  sousTitre={accueilVide ? $t("home_welcome.subtitle") : null} bouton={!accueilVide && isAdmin && !boutonsMasques.has("home_add_music")}
                  {edition} onedition={accueilVide || (boutonsMasques.has("home_customize") && !edition) ? undefined : () => (edition = !edition)} />
    </div>

    {#if accueilVide || !libraryId}
      <HomeWelcome onajouter={addMusic} peutAjouter={isAdmin} {libraryId} />
      <!-- Les playlists sont au profil : elles s'affichent même sans bibliothèque. -->
      <HomePlaylists couvertures={data.playlistCovers} />
      {#if montrerRecents}
        <HomeRecents />
      {/if}
    {:else}
      {#snippet bloc(cle: HomeWidget, id: number)}
        {#if cle === "resume"}
          <HomeResume onajouter={addMusic} peutAjouter={isAdmin} libraryId={id} ancreRecents={montrerRecents}
                      totalTitres={data.stats?.total_tracks ?? data.library?.total_tracks ?? 0} />
        {:else if cle === "for_you" || cle === "custom_mixes" || cle === "decades"}
          <HomeMixes bloc={cle} libraryId={id} genres={data.mixGenres} albums={data.albums} hires={data.stats?.quality_hires ?? 0} />
        {:else if cle === "playlists"}
          <HomePlaylists couvertures={data.playlistCovers} />
        {:else if cle === "genres"}
          <HomeGenres libraryId={id} genres={data.genres} />
        {:else if cle === "recently_added"}
          <HomeRecentlyAdded libraryId={id} albums={data.albums} />
        {:else if cle === "recently_played" && $recent.length > 0}
          <!-- La section vers laquelle mène « Tout voir » du hero. -->
          <HomeRecents />
        {/if}
      {/snippet}

      {#each ordre as cle, i (cle)}
        {@const vu = visible(cle)}
        {#if edition}
          <!-- Mode personnalisation : chaque bloc dans sa carte, masqué ou non. -->
          <section class="-mx-4 p-4 rounded-[22px] border-2 border-(--rg-bd) bg-(--rg-creux) flex flex-col gap-4">
            <div class="flex items-center gap-2">
              <h2 class="min-w-0 truncate text-xs font-bold uppercase tracking-widest text-(--rg-mu)">{$t(titres[cle])}</h2>
              {#if !vu}
                <span class="shrink-0 px-2 py-0.5 rounded-full text-[11px] font-semibold bg-(--rg-s2) text-(--rg-mu)">
                  {$t("home.widget_hidden")}
                </span>
              {/if}
              <span class="flex-1"></span>
              <button type="button" class={fleche} disabled={i === 0} onclick={() => deplacer(cle, true)}
                      title={$t("home.widget_up")} aria-label={$t("home.widget_up")}>
                <Icon icon="lucide:arrow-up" width={16} />
              </button>
              <button type="button" class={fleche} disabled={i === ordre.length - 1} onclick={() => deplacer(cle, false)}
                      title={$t("home.widget_down")} aria-label={$t("home.widget_down")}>
                <Icon icon="lucide:arrow-down" width={16} />
              </button>
              <ToggleSwitch checked={vu} onclick={() => afficher(cle, !vu)}
                            label={vu ? $t("home.widget_hide") : $t("home.widget_show")} />
            </div>
            {#if vu}{@render bloc(cle, libraryId)}{/if}
          </section>
        {:else if vu}
          {@render bloc(cle, libraryId)}
        {/if}
      {/each}
    {/if}
  </div>
</div>

