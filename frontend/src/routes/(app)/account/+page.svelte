<script lang="ts">
  // Accueil au design de RustMusic 0.4 : salutation, reprise, mix, playlists,
  // genres, ajouts récents et historique.
  import { goto } from "$app/navigation";
  import { t } from "$lib/i18n/i18n";
  import { player } from "$lib/stores/player/player.store";
  import { activeProfil } from "$lib/stores/profil/profil.store";
  import { recent } from "$lib/stores/recent/recent.store";
  import { settingsStore } from "$lib/stores/settings/settings.store";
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
                  sousTitre={accueilVide ? $t("home_welcome.subtitle") : null} bouton={!accueilVide && isAdmin} />
    </div>

    {#if accueilVide}
      <HomeWelcome onajouter={addMusic} peutAjouter={isAdmin} {libraryId} />
    {:else}
      <HomeResume onajouter={addMusic} peutAjouter={isAdmin} {libraryId} ancreRecents={montrerRecents}
                  totalTitres={data.stats?.total_tracks ?? data.library?.total_tracks ?? 0} />
    {/if}

    {#if libraryId && !accueilVide}
      <HomeMixes {libraryId} genres={data.mixGenres} albums={data.albums} hires={data.stats?.quality_hires ?? 0} />
    {/if}

    <!-- Les playlists sont au profil : elles s'affichent même sans bibliothèque. -->
    <HomePlaylists couvertures={data.playlistCovers} />

    {#if libraryId && !accueilVide}
      <HomeGenres {libraryId} genres={data.genres} />
      <HomeRecentlyAdded {libraryId} albums={data.albums} />
    {/if}

    <!-- Tout en bas : la section vers laquelle mène « Tout voir » du hero. -->
    {#if montrerRecents}
      <HomeRecents />
    {/if}
  </div>
</div>

