<script lang="ts">
    // Habillage d'une bibliothèque au design de la 0.4 : en-tête (section, nom, chiffres,
    // « Gérer »), puis la page, qui défile elle-même (listes chargées par lots, barres
    // collantes). Les fiches et l'atelier ont leur propre barre : pas d'en-tête au-dessus.
    import { navigating, page } from "$app/state";
    import { fade } from "svelte/transition";

    import LibraryHeader from "$lib/components/library/common/LibraryHeader.svelte";
    import ImportWelcome from "$lib/components/library/common/ImportWelcome.svelte";
    import LibraryImporting from "$lib/components/library/common/LibraryImporting.svelte";
    import LibraryAlbumSkeleton from "$lib/components/library/common/skeleton/LibraryAlbumSkeleton.svelte";
    import LibraryArtistSkeleton from "$lib/components/library/common/skeleton/LibraryArtistSkeleton.svelte";
    import SelectionBar from "$lib/components/ui/selection/SelectionBar.svelte";
    import { ongletCourant, rememberTab } from "$lib/config/libraryTabs";
    import { libraryStore } from "$lib/stores/library/library.store";
    import { libraryHeader } from "$lib/stores/library/libraryHeader";
    import { pinsStore } from "$lib/stores/library/pins.store";
    import { artistCheck } from "$lib/stores/library/artistCheck.store";
    import { watchPlayStats } from "$lib/stores/library/playStats.store";
    import { watchLibraryEvents } from "$lib/stores/library/libraryEvents.store";

    let { data, children } = $props();

    const library = $derived(data.library);
    const pathname = $derived(page.url.pathname);

    // Album, artiste, morceau, période, genre, compositeur : fiches à barre de retour ; l'atelier aussi.
    const isFocusedView = $derived(
        /^\/library\/\d+\/tags\/?$/.test(pathname)
            || /^\/library\/\d+\/(albums|artists|tracks|years|genres|composers)\/[^/]+\/?$/.test(pathname),
    );
    // Les listes ont leur barre d'outils : une bibliothèque vide y cède la place à l'import.
    const avecSaBarre = $derived(/^\/library\/\d+\/(albums|tracks|artists|genres|years|mixes|folders)\/?$/.test(pathname));
    const vide = $derived(avecSaBarre && !$libraryStore.tasks?.running && library.total_tracks === 0);
    // Premier import en cours : son avancement plutôt qu'une liste vide. L'en-tête reste.
    // Seulement si la tâche en cours est bien celle de cette bibliothèque.
    const importEnCours = $derived.by(() => {
        const tasks = $libraryStore.tasks;
        if (!avecSaBarre || !tasks?.running || library.total_tracks !== 0) return false;
        return [tasks["import-start"], tasks["import-listing"], tasks["import-progress"], tasks["rescan-start"], tasks["rescan-progress"]]
            .some((e) => e?.library_id === library.id);
    });

    // Vers la liste des albums ou des artistes, pendant que ses données arrivent : le
    // squelette de la 0.4 (elle l'affichait pendant le chargement de son contenu). Un
    // filtre changé sur la même page ne le fait pas clignoter.
    const attente = $derived.by(() => {
        const to = navigating.to;
        if (!to?.route.id || to.route.id === page.route.id || to.params?.id !== String(library.id)) return null;
        if (to.route.id.endsWith("/library/[id]/albums")) return "albums";
        if (to.route.id.endsWith("/library/[id]/artists")) return "artists";
        return null;
    });

    // Rouvrir la bibliothèque sur la dernière section visitée (0.4).
    $effect(() => {
        rememberTab(library.id, ongletCourant(pathname));
    });

    // Épingles de cette bibliothèque : lues par les menus d'album et d'artiste.
    $effect(() => {
        pinsStore.load(library.id);
    });

    // En direct, comme la 0.4 avec les événements du moteur : vérification des artistes,
    // compteurs d'écoutes, pochettes et portraits trouvés, fin de scan.
    $effect(() => {
        artistCheck.init();
        watchPlayStats();
        return watchLibraryEvents();
    });

    // Une page qui ne pose rien laisse l'en-tête par défaut ; chaque page remet le sien à zéro en partant.
    $effect(() => {
        void library.id;
        return () => libraryHeader.set({});
    });
</script>

<!-- Toute la hauteur que l'habillage donne à la page (zone de contenu du shell). -->
<div class="biblio-maquette h-full flex flex-col relative overflow-hidden">
    {#if vide}
        <ImportWelcome {library} section={ongletCourant(pathname)} />
    {:else}
        {#if !isFocusedView}
            <LibraryHeader {library} />
        {/if}

        <!-- Prend toute la place restante ; chaque page gère son défilement. -->
        <div class="flex-1 min-h-0 overflow-hidden">
            <!-- Par route, pas par adresse : passer d'un album au suivant garde la page (et son contenu pendant le chargement). -->
            {#if importEnCours}
                <LibraryImporting name={library.name} libraryId={library.id} />
            {:else if attente}
                <div class="h-full overflow-hidden pt-16" in:fade={{ duration: 120 }}>
                    {#if attente === "albums"}<LibraryAlbumSkeleton />{:else}<LibraryArtistSkeleton />{/if}
                </div>
            {:else}
                {#key page.route.id}
                    <div class="h-full" in:fade={{ duration: 120, delay: 60 }}>
                        {@render children()}
                    </div>
                {/key}
            {/if}
        </div>
    {/if}
</div>

<!-- Les toasts sont affichés par l'habillage de l'application. -->
<SelectionBar />
