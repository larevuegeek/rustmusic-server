<script lang="ts">
    // Barre latérale (repris de la 0.4) : ouvrir un fichier, navigation, bibliothèque, puis
    // playlists, écoute en ligne et épinglés — sections et playlists à réordonner en mode
    // « Organiser » — et le pied (profil, état du scan). Se replie en colonne d'icônes.
    import Icon from "@iconify/svelte";
    import { goto, invalidateAll } from "$app/navigation";
    import { page } from "$app/state";
    import { untrack } from "svelte";

    import { lang, t } from "$lib/i18n/i18n";
    import { apiFetch } from "$lib/api/http";
    import { sendJson } from "$lib/api/json";
    import { sendOrToast } from "$lib/api/notify";
    import AddLibraryForm from "$lib/components/library/AddLibraryForm.svelte";
    import AddPlaylistPopin from "$lib/components/playlist/popin/AddPlaylistPopin.svelte";
    import SmartPlaylistPopin from "$lib/components/playlist/smart/SmartPlaylistPopin.svelte";
    import { libraryStore } from "$lib/stores/library/library.store";
    import { player } from "$lib/stores/player/player.store";
    import { couverturesPlaylists } from "$lib/stores/playlist/covers.store";
    import { liked } from "$lib/stores/playlist/like.store";
    import { recent } from "$lib/stores/recent/recent.store";
    import { podcastStore } from "$lib/stores/podcast/podcast.store";
    import { activeProfil } from "$lib/stores/profil/profil.store";
    import { radioStore } from "$lib/stores/radio/radio.store";
    import { settingsStore } from "$lib/stores/settings/settings.store";
    import { hiddenButtons } from "$lib/config/shownButtons";
    import { ONGLETS_CHOISISSABLES, readPlacement, readTabs, toggleTab as basculerOnglet, type PlacementOnglets } from "$lib/config/libraryLayout";
    import type { LibraryTabKey } from "$lib/config/libraryTabs";
    import { onlineFeatures } from "$lib/stores/online/online.store";
    import { sidebarOrganize } from "$lib/stores/ui/panels.store";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import { shellSettings } from "$lib/stores/ui/shellSettings.store";
    import { sidebarOpen } from "$lib/stores/ui/sidebar.store";
    import type { MeData } from "$lib/types/response/account";
    import type { Library, LibraryPin } from "$lib/types/response/library";
    import type { Playlist } from "$lib/types/response/playlist";
    import LibrarySelector from "./LibrarySelector.svelte";
    import PlaylistItem from "./PlaylistItem.svelte";
    import SidebarButton from "./SidebarButton.svelte";
    import SidebarFooter from "./SidebarFooter.svelte";
    import SidebarMenu, { type MenuItem } from "./SidebarMenu.svelte";
    import SidebarNav from "./SidebarNav.svelte";
    import SidebarOnline from "./SidebarOnline.svelte";
    import SidebarPins from "./SidebarPins.svelte";
    import SidebarRow from "./SidebarRow.svelte";
    import SidebarThumbnail from "./SidebarThumbnail.svelte";
    import SidebarTitle from "./SidebarTitle.svelte";

    const pathname = $derived(page.url.pathname);
    const replie = $derived($shellSettings.sidebar_collapsed);
    // Repliée, le sélecteur de bibliothèque peut se masquer (Apparence › Boutons affichés, #61)
    const masquerBibliotheque = $derived(replie && hiddenButtons($settingsStore.hidden_buttons).has("collapsed_library"));

    // Le compte, ses bibliothèques et ses playlists (layout de l'application), le profil actif
    const me = $derived(page.data.me as MeData | undefined);
    const libraries = $derived((page.data.libraries ?? []) as Library[]);
    const playlists = $derived((page.data.playlists ?? []) as Playlist[]);
    const isAdmin = $derived(me?.user.role === "admin");
    const profil = $derived(me?.profils.find((p) => p.id === $activeProfil) ?? me?.profils[0] ?? null);

    // La bibliothèque de l'URL, sinon celle par défaut, sinon la première
    const active = $derived(
        libraries.find((l) => pathname.startsWith("/library/") && l.id === Number(page.params.id)) ??
            libraries.find((l) => l.is_default) ??
            libraries[0] ??
            null,
    );
    const libraryId = $derived(active?.id ?? null);

    const montrerLikes = $derived($shellSettings.show_liked_in_playlists);
    const montrerRecents = $derived($shellSettings.show_recent_in_playlists);
    const montrerBoutonsOuvrir = $derived($shellSettings.show_open_buttons);

    // ─── Données de la barre, relues après chaque invalidation (playlist créée, épingle…) ───
    let pins = $state<LibraryPin[]>([]);
    // Partagés avec l'accueil : un cœur donné ailleurs, un historique effacé, et le compte suit
    const likedCount = $derived($liked.paths.size);
    const recentCount = $derived($recent.length);

    async function loadPins(id: number | null) {
        if (id == null) {
            pins = [];
            return;
        }
        const { result } = await sendJson<LibraryPin[]>(`/api/libraries/${id}/pins`);
        if (libraryId === id) pins = result?.data ?? [];
    }

    $effect(() => {
        loadPins(libraryId);
    });

    // `page.data` change à chaque invalidation : compteurs, pochettes, podcasts et radios suivent
    $effect(() => {
        void page.data.playlists;
        couverturesPlaylists.refresh();
        podcastStore.refresh();
        radioStore.refresh();
        // Ce que le serveur ouvre (une question par session)
        void onlineFeatures.load();
        liked.load();
        recent.refresh();
        // La bibliothèque, elle, a son propre suivi juste au-dessus
        untrack(() => loadPins(libraryId));
    });


    // ─── Ordre des sections, et mode « Organiser » ───
    type Section = "playlists" | "online" | "pins";
    const TOUTES: Section[] = ["playlists", "online", "pins"];
    const ordre = $derived.by((): Section[] => {
        const choisi = $shellSettings.sidebar_order.filter((s): s is Section => TOUTES.includes(s as Section));
        return [...new Set([...choisi, ...TOUTES])];
    });
    // Comme la 0.4 : podcasts et radios n'apparaissent qu'activés pour ce profil (et ouverts par le
    // serveur) ; la section Playlists suit son interrupteur des réglages (Apparence).
    const podcastsActifs = $derived($settingsStore.podcasts === "true" && $onlineFeatures.podcasts);
    const radiosActives = $derived($settingsStore.radios === "true" && $onlineFeatures.radios);
    const visible = (s: Section) =>
        s === "pins" ? libraryId != null : s === "online" ? podcastsActifs || radiosActives : $settingsStore.show_sidebar_playlists !== "false";
    const sections = $derived(ordre.filter(visible));
    const sectionTitle = (s: Section) => (s === "playlists" ? $t("nav.playlists") : s === "online" ? $t("podcasts.kicker") : $t("sidebar.pinned"));

    // Les playlists du profil : épinglées d'abord, puis dans l'ordre du serveur
    const rangees = $derived([...playlists].sort((a, b) => Number(b.pinned) - Number(a.pinned) || a.position - b.position));

    /** Lignes de la section Playlists : `liked`, `recent`, `playlist:<id>`, dans l'ordre choisi. */
    const elementsPlaylists = $derived.by((): string[] => {
        const defaut = [...(montrerLikes ? ["liked"] : []), ...(montrerRecents ? ["recent"] : []), ...rangees.map((p) => `playlist:${p.id}`)];
        const rang = new Map($shellSettings.sidebar_playlists_order.map((k, i) => [k, i]));
        // Les inconnues (playlist créée depuis) gardent leur place d'origine, après les rangées.
        return defaut
            .map((k, i) => ({ k, r: rang.get(k) ?? 1000 + i }))
            .sort((a, b) => a.r - b.r)
            .map((x) => x.k);
    });
    const findPlaylist = (k: string) => playlists.find((p) => `playlist:${p.id}` === k) ?? null;

    let edition = $state(false);
    // Demandé depuis un menu : ouvre l'organisation.
    $effect(() => {
        if (!$sidebarOrganize) return;
        sidebarOrganize.set(false);
        if (!replie) edition = true;
    });
    $effect(() => {
        if (replie) edition = false;
    });

    // Tuiles de navigation en édition (ordre, sections affichées), comme l'écran d'accueil d'un téléphone.
    let editionTuiles = $state(false);
    $effect(() => {
        if (replie || readPlacement($settingsStore.library_tabs_position) === "top") editionTuiles = false;
    });

    /** Place la section `de` à l'endroit de `vers` ; les sections masquées gardent leur rang. */
    function moveSection(de: Section, vers: Section) {
        if (de === vers) return;
        const liste = ordre.filter((s) => s !== de);
        const cible = liste.indexOf(vers) + (ordre.indexOf(de) < ordre.indexOf(vers) ? 1 : 0);
        liste.splice(cible, 0, de);
        shellSettings.set("sidebar_order", liste);
    }
    function shiftSection(i: number, sens: -1 | 1) {
        const vers = sections[i + sens];
        if (vers) moveSection(sections[i], vers);
    }
    async function movePlaylist(de: number, vers: number) {
        if (de === vers) return;
        const cles = [...elementsPlaylists];
        const [x] = cles.splice(de, 1);
        cles.splice(vers, 0, x);
        shellSettings.set("sidebar_playlists_order", cles);
        // Les playlists gardent aussi cet ordre sur le serveur (PUT /api/playlists/order).
        const ids = cles.filter((k) => k.startsWith("playlist:")).map((k) => Number(k.slice(9)));
        await sendOrToast("/api/playlists/order", "PUT", { ids });
    }

    // Glisser-déposer par la poignée (elle capture le pointeur), comme dans la file d'attente.
    let glisse = $state<{ liste: "sections" | "playlists"; depart: number; survol: number } | null>(null);
    function grab(e: PointerEvent, liste: "sections" | "playlists", i: number) {
        if (e.button !== 0) return;
        e.preventDefault();
        e.stopPropagation();
        glisse = { liste, depart: i, survol: i };
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    }
    function drag(e: PointerEvent) {
        if (!glisse) return;
        const attr = glisse.liste === "sections" ? "data-sec-i" : "data-pl-i";
        const el = document.elementFromPoint(e.clientX, e.clientY)?.closest(`[${attr}]`) as HTMLElement | null;
        if (el) glisse = { ...glisse, survol: Number(el.getAttribute(attr)) };
    }
    function drop() {
        if (glisse) {
            if (glisse.liste === "sections") moveSection(sections[glisse.depart], sections[glisse.survol]);
            else movePlaylist(glisse.depart, glisse.survol);
        }
        glisse = null;
    }

    // Pastille sur le « … » quand un raccourci est masqué : c'est là qu'on le retrouve.
    const raccourcisMasques = $derived(
        [montrerLikes, montrerRecents, montrerBoutonsOuvrir, $shellSettings.show_pinned_albums, $shellSettings.show_pinned_artists].filter((v) => !v).length,
    );

    function genreLabel(genre: string, n: number): string {
        if (n === 0) return `${genre} · ${$t("sidebar.empty")}`;
        const titres = n === 1 ? $t("home.track_one") : $t("home.tracks_n").replace("{n}", n.toLocaleString($lang));
        return `${genre} · ${titres}`;
    }

    function nav(path: string) {
        goto(path);
        sidebarOpen.set(false);
    }

    // ─── Ouvrir un fichier ou un dossier de cet appareil : lu dans l'onglet ───
    let fileInput = $state<HTMLInputElement>();
    let folderInput = $state<HTMLInputElement>();
    let m3uInput = $state<HTMLInputElement>();

    function openFiles(event: Event) {
        const input = event.currentTarget as HTMLInputElement;
        const files = [...(input.files ?? [])];
        input.value = "";
        if (files.length) player.playFiles(files);
    }

    /** Importe un fichier M3U : ses morceaux trouvés forment une playlist. */
    async function importM3u(event: Event) {
        const input = event.currentTarget as HTMLInputElement;
        const file = input.files?.[0];
        input.value = "";
        if (!file) return;
        const body = new FormData();
        body.append("playlist", file);
        await apiFetch("/api/playlists/m3u", { method: "POST", body });
        await invalidateAll();
    }

    const newPlaylist = () => popinStore.open($t("playlist.new"), AddPlaylistPopin, {}, { icon: "material-symbols:queue-music-rounded" });
    // Le compositeur de règles, en popin comme dans la 0.4
    const newSmartPlaylist = () => popinStore.open($t("playlist.new_smart"), SmartPlaylistPopin, {}, { size: "xl", icon: "lucide:sparkles", flush: true });
    const newLibrary = () => popinStore.open($t("library.create_library"), AddLibraryForm, {}, { size: "lg", icon: "lucide:library" });

    // ─── Menus ───
    // Le menu ouvert retient sa zone, pas ses entrées : les cases cochées suivent pendant qu'il reste ouvert.
    type Zone = "playlists" | "library" | "open";
    let menu = $state<{ x: number; y: number; zone: Zone } | null>(null);
    function openMenu(e: MouseEvent, zone: Zone) {
        const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
        menu = { x: r.right, y: r.bottom + 4, zone };
    }

    const afficher = (key: "show_liked_in_playlists" | "show_recent_in_playlists" | "show_pinned_albums" | "show_pinned_artists" | "show_open_buttons", label: string): MenuItem => ({
        icon: "material-symbols:visibility-outline-rounded",
        label,
        checked: $shellSettings[key],
        action: () => shellSettings.toggle(key),
    });

    const playlistZoneItems = $derived<MenuItem[]>([
        { icon: "material-symbols:upload-file-outline-rounded", label: $t("ui.importer_un_m3u"), action: () => m3uInput?.click() },
        { icon: "material-symbols:swap-vert-rounded", label: $t("sidebar.organize_menu"), action: () => (edition = true), disabled: replie },
        null,
        afficher("show_liked_in_playlists", $t("playlist_page.liked_title")),
        afficher("show_recent_in_playlists", $t("playlist_page.recent_title")),
        afficher("show_pinned_albums", $t("sidebar.pinned_albums")),
        afficher("show_pinned_artists", $t("sidebar.pinned_artists")),
        afficher("show_open_buttons", `${$t("nav.import_file")} · ${$t("nav.import_folder")}`),
    ]);

    // Où et quelles sections de la bibliothèque proposer (0.4, LibraryTabsOptions) : partagé
    // par les deux menus « … » du haut de la barre, comme la page Apparence.
    const placementOnglets = $derived(readPlacement($settingsStore.library_tabs_position));
    const ongletsRetenus = $derived(readTabs($settingsStore.library_tabs));
    const PLACEMENTS: { valeur: PlacementOnglets; labelKey: string; icon: string }[] = [
        { valeur: "sidebar", labelKey: "settings.library_tabs_sidebar", icon: "material-symbols:left-panel-open-outline-rounded" },
        { valeur: "top", labelKey: "settings.library_tabs_top", icon: "material-symbols:top-panel-open-outline-rounded" },
        { valeur: "both", labelKey: "settings.library_tabs_both", icon: "material-symbols:space-dashboard-outline-rounded" },
    ];
    /** Garde l'ordre choisi, et refuse de tout décocher. */
    function toggleTab(cle: LibraryTabKey) {
        const suivant = basculerOnglet(ongletsRetenus, cle);
        if (suivant) settingsStore.set("library_tabs", JSON.stringify(suivant));
    }
    const ongletsItems = $derived<MenuItem[]>([
        { heading: $t("settings.library_tabs") },
        ...PLACEMENTS.map((p): MenuItem => ({
            icon: p.icon,
            label: $t(p.labelKey),
            checked: placementOnglets === p.valeur,
            keepOpen: true,
            action: () => settingsStore.set("library_tabs_position", p.valeur),
        })),
        null,
        { heading: $t("settings.library_tabs_shown") },
        ...ONGLETS_CHOISISSABLES.map((o): MenuItem => {
            const dernier = ongletsRetenus.length === 1 && ongletsRetenus.includes(o.key);
            return {
                icon: o.icon,
                label: $t(o.labelKey),
                hint: dernier ? $t("settings.library_tabs_last") : undefined,
                checked: ongletsRetenus.includes(o.key),
                disabled: dernier,
                keepOpen: true,
                action: () => toggleTab(o.key),
            };
        }),
    ]);
    const modifierTuiles = $derived<MenuItem>({
        icon: "material-symbols:apps-rounded",
        label: $t("sidebar.edit_tiles"),
        action: () => (editionTuiles = true),
        disabled: replie || placementOnglets === "top",
    });
    const reglagesAffichage: MenuItem = {
        icon: "material-symbols:tune-rounded",
        label: $t("playlist.display_settings"),
        action: () => nav("/account/settings/appearance"),
    };

    const libraryZoneItems = $derived<MenuItem[]>(
        active
            ? [
                  { icon: "material-symbols:tune-rounded", label: $t("library_head.manage"), action: () => nav(`/library/${active.id}/manage`) },
                  { icon: "material-symbols:bar-chart-rounded", label: $t("stats.title"), action: () => nav(`/library/${active.id}/stats`) },
                  { icon: "material-symbols:sell-outline-rounded", label: $t("sidebar.audit"), action: () => nav(`/library/${active.id}/tags`) },
                  null,
                  afficher("show_open_buttons", `${$t("nav.import_file")} · ${$t("nav.import_folder")}`),
                  null,
                  modifierTuiles,
                  ...ongletsItems,
                  null,
                  reglagesAffichage,
              ]
            : [],
    );

    const openZoneItems = $derived<MenuItem[]>([
        modifierTuiles,
        null,
        ...ongletsItems,
        null,
        {
            icon: "material-symbols:visibility-off-outline-rounded",
            label: $t("sidebar.hide_open_buttons"),
            hint: $t("server.show_again_hint"),
            action: () => shellSettings.set("show_open_buttons", false),
        },
        null,
        reglagesAffichage,
    ]);
</script>

{#snippet secPlaylists()}
    {#if !replie}
        <SidebarTitle titre={$t("nav.playlists")} aide={$t("playlists_view.all")} onclick={() => nav("/playlists")}>
            {#snippet actions()}
                <SidebarButton icon="material-symbols:auto-awesome-outline-rounded" label={$t("playlist.new_smart")} taille={16} onclick={newSmartPlaylist} />
                <SidebarButton icon="material-symbols:add-rounded" label={$t("playlist.new")} taille={16} onclick={newPlaylist} />
                <SidebarButton icon="material-symbols:more-horiz" label={$t("playlist.options")} taille={16} onclick={(e) => openMenu(e, "playlists")}>
                    {#if raccourcisMasques > 0}
                        <span class="absolute top-1 right-1 w-1.5 h-1.5 rounded-full bg-(--sb-g)"></span>
                    {/if}
                </SidebarButton>
            {/snippet}
        </SidebarTitle>
    {/if}

    {#each elementsPlaylists as k (k)}{@render lignePlaylist(k, false)}{/each}
{/snippet}

{#snippet lignePlaylist(k: string, edite: boolean)}
    {#if k === "liked"}
        <SidebarRow
            titre={$t("playlist_page.liked_title")}
            sousTitre={genreLabel($t("sidebar.playlist"), likedCount)}
            replie={replie && !edite}
            actif={!edite && pathname === "/playlist/liked"}
            onclick={() => nav("/playlist/liked")}
        >
            {#snippet vignette()}
                <SidebarThumbnail couvertures={$couverturesPlaylists.liked ?? []} couleur="#f43f5e" icone="material-symbols:favorite-rounded" />
            {/snippet}
        </SidebarRow>
    {:else if k === "recent"}
        <SidebarRow
            titre={$t("playlist_page.recent_title")}
            sousTitre={genreLabel($t("sidebar.history"), recentCount)}
            replie={replie && !edite}
            actif={!edite && pathname === "/playlist/recent"}
            onclick={() => nav("/playlist/recent")}
        >
            {#snippet vignette()}
                <SidebarThumbnail couvertures={$couverturesPlaylists.recent ?? []} couleur="#0ea5e9" icone="material-symbols:history-rounded" />
            {/snippet}
        </SidebarRow>
    {:else}
        {@const playlist = findPlaylist(k)}
        {#if playlist}
            <PlaylistItem {playlist} replie={replie && !edite} couvertures={$couverturesPlaylists[`playlist:${playlist.id}`] ?? []} />
        {/if}
    {/if}
{/snippet}

{#snippet secOnline()}
    <SidebarOnline {replie} {podcastsActifs} {radiosActives} onnav={nav} />
{/snippet}

{#snippet secPins()}
    {#if libraryId != null}
        <SidebarPins {libraryId} {pins} {replie} onchange={() => invalidateAll()} />
    {/if}
{/snippet}

<aside
    class="sidebar h-full shrink-0 flex flex-col gap-3 overflow-y-auto overflow-x-hidden smart-scroll
           bg-(--sb-bg) border-r border-(--sb-sep) transition-[width] duration-200
           {replie ? 'w-19 items-center pt-3 pb-3' : 'w-72 px-4 pt-4 pb-3'}"
    aria-label={$t("nav.library")}
>
    <!-- ─── Haut : ouvrir, navigation, bibliothèque. Le logo est dans la barre du haut. ─── -->
    <div class="shrink-0 flex flex-col gap-3 {replie ? 'items-center' : ''}">
        {#if montrerBoutonsOuvrir && !replie}
            <div class="flex items-center gap-2">
                {#each [
                    { icone: "material-symbols:audio-file-outline-rounded", label: $t("nav.import_file"), action: () => fileInput?.click() },
                    { icone: "material-symbols:create-new-folder-outline-rounded", label: $t("nav.import_folder"), action: () => folderInput?.click() },
                ] as bouton (bouton.icone)}
                    <button
                        type="button"
                        class="flex-1 h-9 flex items-center justify-center gap-1.5 rounded-lg cursor-pointer transition-colors
                               text-xs font-semibold bg-(--sb-s1) border border-(--sb-bd) text-(--sb-tx2) hover:border-(--sb-bd2) hover:text-(--sb-tx)"
                        onclick={bouton.action}
                        title={$t("server.open_local_hint")}
                    >
                        <Icon icon={bouton.icone} width="17" />
                        {bouton.label}
                    </button>
                {/each}
                <SidebarButton icon="material-symbols:more-horiz" label={$t("nav.open")} onclick={(e) => openMenu(e, "open")} />
            </div>
            <!-- Part avec la section. -->
            <div class="h-px bg-linear-to-r from-transparent via-(--sb-mu)/40 to-transparent" role="presentation"></div>
        {/if}
        <input bind:this={fileInput} type="file" accept="audio/*,.flac,.m4a,.opus,.ogg" multiple class="hidden" onchange={openFiles} />
        <input bind:this={folderInput} type="file" webkitdirectory multiple class="hidden" onchange={openFiles} />
        <input bind:this={m3uInput} type="file" accept=".m3u,.m3u8" class="hidden" onchange={importM3u} />

        <SidebarNav {libraryId} {replie} bind:edition={editionTuiles} />

        {#if libraries.length === 0}
            {#if isAdmin}
                <button
                    type="button"
                    class="flex items-center gap-3 rounded-xl cursor-pointer transition-colors bg-(--sb-s1) border border-dashed border-(--sb-bd2) hover:border-(--sb-g)
                           {replie ? 'p-1.75' : 'w-full py-2 pr-2.5 pl-2'}"
                    onclick={newLibrary}
                    title={$t("library.create_library")}
                >
                    <span class="w-9 h-9 rounded-[9px] shrink-0 flex items-center justify-center bg-(--sb-gbg) text-(--sb-g)">
                        <Icon icon="material-symbols:add-rounded" width="22" />
                    </span>
                    {#if !replie}
                        <span class="flex flex-col gap-px min-w-0 text-left">
                            <b class="text-sm font-bold truncate text-(--sb-tx)">{$t("library.no_library")}</b>
                            <small class="text-xs truncate text-(--sb-g) font-semibold">{$t("library.create")}</small>
                        </span>
                    {/if}
                </button>
            {:else if !replie}
                <div class="flex items-center gap-3 rounded-xl w-full py-2 pr-2.5 pl-2 bg-(--sb-s1) border border-dashed border-(--sb-bd2)">
                    <span class="w-9 h-9 rounded-[9px] shrink-0 flex items-center justify-center bg-(--sb-s2) text-(--sb-mu)">
                        <Icon icon="lucide:library" width="18" />
                    </span>
                    <span class="flex flex-col gap-px min-w-0">
                        <b class="text-sm font-bold truncate text-(--sb-tx)">{$t("library.no_library")}</b>
                        <small class="text-xs leading-snug text-(--sb-mu)">{$t("server.no_library_admin")}</small>
                    </span>
                </div>
            {/if}
        {:else}
            <div class="flex gap-2">
                {#if !masquerBibliotheque}<LibrarySelector {libraries} {active} {isAdmin} {replie} />{/if}
                <!-- Ses réglages vivent dans le « … » de Fichier / Dossier ; masqués, il reprend le relais. -->
                {#if !replie && !montrerBoutonsOuvrir}
                    <button
                        type="button"
                        class="w-9 shrink-0 rounded-xl flex items-center justify-center cursor-pointer transition-colors
                               bg-(--sb-s1) border border-(--sb-bd) text-(--sb-tx2) hover:border-(--sb-bd2) hover:text-(--sb-tx)"
                        onclick={(e) => openMenu(e, "library")}
                        title={$t("sidebar.library_options")}
                        aria-label={$t("sidebar.library_options")}
                    >
                        <Icon icon="material-symbols:more-vert" width="20" />
                    </button>
                {/if}
            </div>
        {/if}
    </div>

    <!-- ─── Milieu : playlists, écoute en ligne et épinglés, seule zone qui défile.
         Repliée, sans barre de défilement : elle mangerait la colonne. ─── -->
    <div
        class="flex flex-col border-t border-(--sb-sep)
               {replie
                 ? 'flex-1 min-h-0 w-full items-center gap-2 py-2 overflow-y-auto overflow-x-hidden [scrollbar-width:none]'
                 : 'flex-[1_0_140px] min-h-35 gap-0.5 -mx-2 px-2 pb-8 overflow-y-auto overflow-x-hidden smart-scroll sb-liste-fondu'}"
    >
        {#if edition}
            <!-- ─── Organiser : sections et playlists, glissées par leur poignée ─── -->
            <div class="sticky top-0 z-10 -mx-2 px-2 pt-2 pb-1 bg-(--sb-bg)">
                <div class="flex items-center gap-2 py-2 pl-2.5 pr-1.5 rounded-xl bg-(--sb-gbg) border border-(--sb-gbd)">
                    <Icon icon="material-symbols:swap-vert-rounded" width="18" class="shrink-0 text-(--sb-g)" />
                    <span class="flex-1 min-w-0 text-xs leading-snug text-(--sb-tx2)">{$t("sidebar.organize_hint")}</span>
                    <button type="button" onclick={() => (edition = false)}
                            class="shrink-0 h-7 px-2.5 rounded-lg cursor-pointer text-xs font-bold bg-(--sb-g) text-white dark:text-[#04140a] hover:brightness-110">
                        {$t("sidebar.organize_done")}
                    </button>
                </div>
            </div>
            {#each sections as s, i (s)}
                <div data-sec-i={i}
                     class="mt-2 rounded-xl border p-1.5 transition-colors
                            {glisse?.liste === 'sections' && glisse.survol === i ? 'border-(--sb-g) bg-(--sb-gbg)' : 'border-dashed border-(--sb-bd2)'}
                            {glisse?.liste === 'sections' && glisse.depart === i ? 'opacity-60' : ''}">
                    <div class="flex items-center gap-0.5">
                        <span role="presentation" title={$t("sidebar.move")}
                              class="w-6 h-7.5 shrink-0 flex items-center justify-center cursor-grab active:cursor-grabbing touch-none text-(--sb-mu) hover:text-(--sb-tx)"
                              onpointerdown={(e) => grab(e, "sections", i)} onpointermove={drag} onpointerup={drop} onpointercancel={() => (glisse = null)}>
                            <Icon icon="material-symbols:drag-indicator" width="18" />
                        </span>
                        <span class="flex-1 min-w-0 truncate text-xs font-bold uppercase tracking-[.08em] text-(--sb-hd)">{sectionTitle(s)}</span>
                        {#if i > 0}<SidebarButton icon="material-symbols:keyboard-arrow-up-rounded" label={$t("sidebar.move_up")} taille={18} onclick={() => shiftSection(i, -1)} />{/if}
                        {#if i < sections.length - 1}<SidebarButton icon="material-symbols:keyboard-arrow-down-rounded" label={$t("sidebar.move_down")} taille={18} onclick={() => shiftSection(i, 1)} />{/if}
                    </div>
                    {#if s === "playlists"}
                        {#each elementsPlaylists as k, j (k)}
                            <div data-pl-i={j}
                                 class="flex items-center gap-0.5 rounded-lg transition-colors
                                        {glisse?.liste === 'playlists' && glisse.survol === j ? 'bg-(--sb-gbg)' : ''}
                                        {glisse?.liste === 'playlists' && glisse.depart === j ? 'opacity-60' : ''}">
                                <span role="presentation" title={$t("sidebar.move")}
                                      class="w-6 h-10 shrink-0 flex items-center justify-center cursor-grab active:cursor-grabbing touch-none text-(--sb-mu) hover:text-(--sb-tx)"
                                      onpointerdown={(e) => grab(e, "playlists", j)} onpointermove={drag} onpointerup={drop} onpointercancel={() => (glisse = null)}>
                                    <Icon icon="material-symbols:drag-indicator" width="18" />
                                </span>
                                <!-- Inerte pendant l'organisation : ni navigation ni menu par mégarde. -->
                                <div class="flex-1 min-w-0 pointer-events-none">{@render lignePlaylist(k, true)}</div>
                            </div>
                        {:else}
                            <p class="px-2 py-1.5 text-xs text-(--sb-mu)">{$t("sidebar.organize_no_playlist")}</p>
                        {/each}
                    {/if}
                </div>
            {/each}
        {:else}
            {#each sections as s (s)}
                {#if s === "playlists"}{@render secPlaylists()}{:else if s === "online"}{@render secOnline()}{:else}{@render secPins()}{/if}
            {/each}
        {/if}
    </div>

    <!-- ─── Pied : profil et état du scan ─── -->
    <SidebarFooter library={active} {profil} {replie} />
</aside>

{#if menu}
    <SidebarMenu x={menu.x} y={menu.y} items={menu.zone === "playlists" ? playlistZoneItems : menu.zone === "library" ? libraryZoneItems : openZoneItems} onclose={() => (menu = null)} />
{/if}
