<script lang="ts">
    // Albums et artistes épinglés de la bibliothèque ouverte (repris de la 0.4) : une carte
    // d'accueil tant qu'il n'y en a aucun, puis deux sections, chacune avec son « … ».
    import Icon from "@iconify/svelte";
    import { goto } from "$app/navigation";
    import { page } from "$app/state";

    import { t } from "$lib/i18n/i18n";
    import { sendJson } from "$lib/api/json";
    import { sendOrToast } from "$lib/api/notify";
    import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
    import { player } from "$lib/stores/player/player.store";
    import { shellSettings } from "$lib/stores/ui/shellSettings.store";
    import { sidebarOpen } from "$lib/stores/ui/sidebar.store";
    import type { LibraryPin, PaginatedTracks, TrackListRow } from "$lib/types/response/library";
    import { hue } from "$lib/utils/text";
    import SidebarButton from "./SidebarButton.svelte";
    import SidebarMenu, { type MenuItem } from "./SidebarMenu.svelte";
    import SidebarRow from "./SidebarRow.svelte";
    import SidebarThumbnail from "./SidebarThumbnail.svelte";
    import SidebarTitle from "./SidebarTitle.svelte";

    let { libraryId, pins, replie = false, onchange }: { libraryId: number; pins: LibraryPin[]; replie?: boolean; onchange: () => void } = $props();

    const montrerAlbums = $derived($shellSettings.show_pinned_albums);
    const montrerArtistes = $derived($shellSettings.show_pinned_artists);
    const albums = $derived(montrerAlbums ? pins.filter((p) => p.kind === "album") : []);
    const artistes = $derived(montrerArtistes ? pins.filter((p) => p.kind === "artist") : []);
    // Sans aucune épingle, la carte d'accueil, jusqu'à ce qu'on la ferme (choix retenu).
    const accueil = $derived(!replie && !$shellSettings.pins_hint_dismissed && (montrerAlbums || montrerArtistes) && albums.length === 0 && artistes.length === 0);

    const pathname = $derived(page.url.pathname);

    // Le morceau en cours : égaliseur sur son album et son artiste, et « Épingler l'album en cours ».
    const enCours = $derived($player.media || $player.libraryId !== libraryId ? null : ($player.queue[$player.index] ?? null));
    const albumEnLecture = $derived(enCours?.album_id ?? null);
    const artisteEnLecture = $derived(enCours?.library_artist_id ?? null);

    type Kind = "album" | "artist";
    const segment = (kind: string) => (kind === "album" ? "albums" : "artists");
    const pinLink = (pin: LibraryPin) => `/library/${libraryId}/${segment(pin.kind)}/${pin.id}`;

    let menu = $state<{ pin: LibraryPin; x: number; y: number } | null>(null);
    let menuSection = $state<{ kind: Kind; x: number; y: number } | null>(null);

    function goTo(pin: LibraryPin) {
        goto(pinLink(pin));
        sidebarOpen.set(false);
    }

    async function setPin(kind: string, id: string, on: boolean) {
        await sendOrToast(`/api/libraries/${libraryId}/pins/${segment(kind)}/${id}`, on ? "POST" : "DELETE");
        onchange();
    }

    async function play(pin: LibraryPin) {
        let tracks: TrackListRow[] = [];
        if (pin.kind === "album") {
            tracks = (await sendJson<TrackListRow[]>(`/api/libraries/${libraryId}/albums/${pin.id}/tracks`)).result?.data ?? [];
        } else {
            tracks = (await sendJson<PaginatedTracks>(`/api/libraries/${libraryId}/artist-tracks/${pin.id}?limit=500`)).result?.data?.tracks ?? [];
        }
        if (tracks.length) player.playList(tracks, 0, libraryId);
    }

    function openSection(kind: Kind, e: MouseEvent) {
        const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
        menuSection = { kind, x: r.right, y: r.bottom + 4 };
    }

    const pinItems = (pin: LibraryPin): MenuItem[] => [
        { icon: "material-symbols:open-in-new-rounded", label: $t("sidebar.open"), action: () => goTo(pin) },
        { icon: "material-symbols:play-arrow-rounded", label: $t("sidebar.play"), action: () => play(pin) },
        null,
        { icon: "material-symbols:keep-off-outline-rounded", label: $t("sidebar.unpin"), action: () => setPin(pin.kind, pin.id, false) },
    ];

    function sectionItems(kind: Kind): MenuItem[] {
        const id = kind === "album" ? albumEnLecture : artisteEnLecture;
        const dejaEpingle = !!id && pins.some((p) => p.kind === kind && p.id === id);
        return [
            {
                icon: "material-symbols:keep-outline-rounded",
                label: kind === "album" ? $t("sidebar.pin_playing_album") : $t("sidebar.pin_playing_artist"),
                hint: (kind === "album" ? enCours?.album : (enCours?.album_artist ?? enCours?.artist)) ?? undefined,
                disabled: !id || dejaEpingle,
                action: () => id && setPin(kind, id, true),
            },
            {
                icon: kind === "album" ? "material-symbols:album-outline-rounded" : "material-symbols:mic-external-on-outline-rounded",
                label: kind === "album" ? $t("sidebar.browse_albums") : $t("sidebar.browse_artists"),
                action: () => goto(`/library/${libraryId}/${segment(kind)}`),
            },
            null,
            {
                icon: "material-symbols:visibility-off-outline-rounded",
                label: $t("sidebar.hide_section"),
                hint: $t("server.show_again_hint"),
                action: () => shellSettings.set(kind === "album" ? "show_pinned_albums" : "show_pinned_artists", false),
            },
        ];
    }
</script>

<!-- Rien d'épinglé : une carte d'accueil plutôt que deux sections vides. -->
{#if accueil}
    <div class="relative mt-3 p-3 rounded-xl bg-(--sb-s1) border border-(--sb-bd)">
        <button
            type="button"
            class="absolute top-1.5 right-1.5 w-6 h-6 rounded-md flex items-center justify-center cursor-pointer transition-colors text-(--sb-mu) hover:bg-(--sb-s2) hover:text-(--sb-tx)"
            onclick={() => shellSettings.set("pins_hint_dismissed", true)}
            title={$t("common.close")}
            aria-label={$t("common.close")}
        >
            <Icon icon="material-symbols:close-rounded" width="16" />
        </button>

        <div class="flex items-center gap-2.5 pr-6">
            <span class="w-8 h-8 rounded-lg shrink-0 flex items-center justify-center bg-(--sb-gbg) text-(--sb-g)">
                <Icon icon="material-symbols:keep-outline-rounded" width="18" class="sb-icone" />
            </span>
            <b class="text-[13px] font-bold leading-tight text-(--sb-tx)">{$t("sidebar.pins_empty_title")}</b>
        </div>
        <p class="mt-2 text-xs leading-snug text-(--sb-mu)">{$t("sidebar.pins_empty_desc")}</p>

        <div class="mt-2.5 flex gap-1.5">
            {#each [
                { montrer: montrerAlbums, icone: "material-symbols:album-outline-rounded", label: $t("library.albums"), cle: "albums" },
                { montrer: montrerArtistes, icone: "material-symbols:mic-external-on-outline-rounded", label: $t("library.artists"), cle: "artists" },
            ].filter((b) => b.montrer) as b (b.cle)}
                <button
                    type="button"
                    class="h-7 px-3 flex items-center gap-1.5 rounded-full cursor-pointer transition-colors text-xs font-semibold bg-(--sb-s2) text-(--sb-tx2) hover:text-(--sb-tx) hover:brightness-125"
                    onclick={() => { goto(`/library/${libraryId}/${b.cle}`); sidebarOpen.set(false); }}
                >
                    <Icon icon={b.icone} width="15" />
                    {b.label}
                </button>
            {/each}
        </div>
    </div>
{/if}

<!-- ─── Albums ─── -->
{#if !replie && albums.length > 0}
    <SidebarTitle titre={$t("sidebar.pinned_albums")}>
        {#snippet actions()}
            <SidebarButton icon="material-symbols:more-horiz" label={$t("sidebar.pinned_albums")} taille={16} onclick={(e) => openSection("album", e)} />
        {/snippet}
    </SidebarTitle>
{/if}

{#each albums as pin (pin.kind + pin.id)}
    <SidebarRow
        titre={pin.title}
        sousTitre={[$t("sidebar.album"), pin.subtitle].filter(Boolean).join(" · ")}
        {replie}
        actif={pathname === pinLink(pin)}
        enLecture={albumEnLecture === pin.id}
        onclick={() => goTo(pin)}
        onmenu={(x, y) => (menu = { pin, x, y })}
    >
        {#snippet vignette()}
            <SidebarThumbnail couvertures={pin.cover ? [pin.cover] : []} couleur="oklch(0.62 0.12 {hue(pin.title)})" icone="material-symbols:album-rounded" />
        {/snippet}
    </SidebarRow>
{/each}

<!-- ─── Artistes ─── -->
{#if !replie && artistes.length > 0}
    <SidebarTitle titre={$t("sidebar.pinned_artists")}>
        {#snippet actions()}
            <SidebarButton icon="material-symbols:more-horiz" label={$t("sidebar.pinned_artists")} taille={16} onclick={(e) => openSection("artist", e)} />
        {/snippet}
    </SidebarTitle>
{/if}

{#if artistes.length > 0}
    <div class="flex {replie ? 'flex-col items-center gap-2' : 'flex-wrap gap-3 px-1 pb-3'}">
        {#each artistes as pin (pin.kind + pin.id)}
            {@const actif = pathname === pinLink(pin)}
            <button
                type="button"
                class="group flex flex-col items-center gap-1.5 text-xs text-center cursor-pointer {replie ? '' : 'w-16'}"
                onclick={() => goTo(pin)}
                oncontextmenu={(e) => { e.preventDefault(); menu = { pin, x: e.clientX, y: e.clientY }; }}
                title={pin.title}
                aria-current={actif ? "page" : undefined}
            >
                <span class="rounded-full overflow-hidden shrink-0 {replie ? 'w-11 h-11' : 'w-13 h-13'}
                             {actif || artisteEnLecture === pin.id ? 'ring-2 ring-(--sb-g)' : 'ring-1 ring-(--sb-bd) group-hover:ring-2 group-hover:ring-(--sb-bd2)'}">
                    {#if pin.cover}
                        <CoverImg path={pin.cover} alt="" class="w-full h-full" />
                    {:else}
                        <span class="sb-vignette text-base font-bold" style="--c: oklch(0.62 0.12 {hue(pin.title)});">{pin.title.charAt(0).toUpperCase()}</span>
                    {/if}
                </span>
                {#if !replie}
                    <span class="w-full truncate {actif ? 'text-(--sb-g) font-semibold' : 'text-(--sb-tx2)'}">{pin.title}</span>
                {/if}
            </button>
        {/each}
    </div>
{/if}

{#if menu}
    <SidebarMenu x={menu.x} y={menu.y} title={menu.pin.title} items={pinItems(menu.pin)} onclose={() => (menu = null)} />
{/if}

{#if menuSection}
    <SidebarMenu x={menuSection.x} y={menuSection.y} items={sectionItems(menuSection.kind)} onclose={() => (menuSection = null)} />
{/if}
