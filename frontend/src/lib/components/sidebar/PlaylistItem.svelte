<script lang="ts">
    // Une playlist de la barre latérale (repris de la 0.4) : vignette en mosaïque, nombre
    // de titres, et son menu (lire, épingler, modifier, exporter, supprimer).
    import { goto, invalidateAll } from "$app/navigation";
    import { page } from "$app/state";

    import { lang, t } from "$lib/i18n/i18n";
    import { apiFetch } from "$lib/api/http";
    import { sendJson } from "$lib/api/json";
    import { sendOrToast } from "$lib/api/notify";
    import EditPlaylistPopin from "$lib/components/playlist/popin/EditPlaylistPopin.svelte";
    import SmartPlaylistPopin from "$lib/components/playlist/smart/SmartPlaylistPopin.svelte";
    import { player } from "$lib/stores/player/player.store";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import { sidebarOpen } from "$lib/stores/ui/sidebar.store";
    import type { TrackListRow } from "$lib/types/response/library";
    import type { Playlist } from "$lib/types/response/playlist";
    import SidebarMenu, { type MenuItem } from "./SidebarMenu.svelte";
    import SidebarRow from "./SidebarRow.svelte";
    import SidebarThumbnail from "./SidebarThumbnail.svelte";

    let { playlist, couvertures = [], replie = false }: { playlist: Playlist; couvertures?: string[]; replie?: boolean } = $props();

    let menu = $state<{ x: number; y: number } | null>(null);

    const sousTitre = $derived.by(() => {
        const n = playlist.track_count;
        const genre = playlist.is_smart ? $t("sidebar.playlist_auto") : $t("sidebar.playlist");
        // Une playlist auto pas encore évaluée compte 0 : ne pas la dire vide.
        if (n === 0) return playlist.is_smart ? genre : `${genre} · ${$t("sidebar.empty")}`;
        const titres = n === 1 ? $t("home.track_one") : $t("home.tracks_n").replace("{n}", n.toLocaleString($lang));
        return `${genre} · ${titres}`;
    });

    async function play() {
        const { result } = await sendJson<TrackListRow[]>(`/api/playlists/${playlist.id}/tracks`);
        const tracks = result?.data ?? [];
        if (tracks.length) player.playList(tracks, 0);
    }

    async function togglePin() {
        await sendOrToast(`/api/playlists/${playlist.id}/pinned`, "PUT", { pinned: !playlist.pinned });
        await invalidateAll();
    }

    function edit() {
        // Comme dans la 0.4 : les règles ou la fiche, en popin
        if (playlist.is_smart) popinStore.open($t("playlist.new_smart"), SmartPlaylistPopin, { playlistId: playlist.id }, { size: "xl", icon: "lucide:sparkles", flush: true });
        else popinStore.open($t("playlist.edit"), EditPlaylistPopin, { playlist }, { icon: "material-symbols:edit-outline-rounded" });
    }

    /** Le .m3u8 de la playlist, téléchargé (cookie de session compris). */
    async function exportM3u() {
        const res = await apiFetch(`/api/playlists/${playlist.id}/m3u`);
        if (!res.ok) return;
        const url = URL.createObjectURL(await res.blob());
        const link = Object.assign(document.createElement("a"), { href: url, download: `${playlist.name}.m3u` });
        link.click();
        URL.revokeObjectURL(url);
    }

    async function remove() {
        if (!confirm(`${$t("playlist.delete")} « ${playlist.name} » ?`)) return;
        await sendOrToast(`/api/playlists/${playlist.id}`, "DELETE");
        if (page.url.pathname === `/playlist/${playlist.id}`) await goto("/account");
        await invalidateAll();
    }

    const items = $derived<MenuItem[]>([
        { icon: "material-symbols:play-arrow-rounded", label: $t("playlist.play"), action: play, disabled: playlist.track_count === 0 && !playlist.is_smart },
        { icon: playlist.pinned ? "material-symbols:keep-off-outline-rounded" : "material-symbols:keep-outline-rounded", label: playlist.pinned ? $t("sidebar.unpin") : $t("sidebar.pin"), action: togglePin },
        null,
        { icon: playlist.is_smart ? "material-symbols:auto-awesome-outline-rounded" : "material-symbols:edit-outline-rounded", label: playlist.is_smart ? $t("playlist.edit_rules") : $t("playlist.edit"), action: edit },
        { icon: "material-symbols:download-rounded", label: $t("playlist.export_m3u"), action: exportM3u },
        null,
        { icon: "material-symbols:delete-outline-rounded", label: $t("playlist.delete"), action: remove, danger: true },
    ]);
</script>

<SidebarRow
    titre={playlist.name}
    {sousTitre}
    {replie}
    actif={page.url.pathname === `/playlist/${playlist.id}` || page.url.pathname === `/playlist/smart/${playlist.id}`}
    onclick={() => { goto(`/playlist/${playlist.id}`); sidebarOpen.set(false); }}
    onmenu={(x, y) => (menu = { x, y })}
>
    {#snippet vignette()}
        <SidebarThumbnail {couvertures} couleur={playlist.color} icone={playlist.is_smart ? "material-symbols:auto-awesome-outline-rounded" : playlist.icon || "material-symbols:queue-music-rounded"} />
    {/snippet}
</SidebarRow>

{#if menu}
    <SidebarMenu x={menu.x} y={menu.y} title={playlist.name} {items} onclose={() => (menu = null)} />
{/if}
