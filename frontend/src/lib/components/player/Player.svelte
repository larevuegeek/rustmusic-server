<script lang="ts">
    // Le lecteur du bas de l'écran (dock de la 0.4), branché sur le store `player` :
    // lecture dans le navigateur (flux du serveur), radios, épisodes, fichiers de
    // l'appareil. Pochette et titres · commandes et progression · actions, puis la
    // ligne d'état : qualité du son, fichier, chaîne audio, sortie, réseau, tâches.
    import Icon from "@iconify/svelte";
    import { fly } from "svelte/transition";
    import { goto } from "$app/navigation";
    import { motion } from "$lib/utils/motion";
    import { page } from "$app/state";

    import { lang, t } from "$lib/i18n/i18n";
    import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
    import ImgZoom from "$lib/components/ui/tools/ImgZoom.svelte";
    import LoadingRing from "$lib/components/ui/loader/LoadingRing.svelte";
    import StatusBar from "$lib/components/ui/statusbar/StatusBar.svelte";
    import ShortcutsHelp from "$lib/components/player/ShortcutsHelp.svelte";
    import PlayingVersion from "./PlayingVersion.svelte";
    import PlayerProgressBar from "./PlayerProgressBar.svelte";
    import PlayerSoundBar from "./PlayerSoundBar.svelte";
    import RadioPlayerBar from "./RadioPlayerBar.svelte";
    import PlaybackSpeedButton from "./PlaybackSpeedButton.svelte";
    import ChaptersButton from "./ChaptersButton.svelte";
    import PipelineInfoPopover from "./PipelineInfoPopover.svelte";
    import NetworkMenu from "./NetworkMenu.svelte";
    import ServerPlayerPanel from "./ServerPlayerPanel.svelte";
    import { lossyBitrate, player, playerTime } from "$lib/stores/player/player.store";
    import { liked } from "$lib/stores/playlist/like.store";
    import { couleurMorceau } from "$lib/stores/player/trackColor.store";
    import { chapters, chapterAt } from "$lib/stores/podcast/chapters.store";
    import { outputStore } from "$lib/stores/audio/output.store";
    import { lyricsPanelOpened, queuePanelOpened, serverPanel, toggleLyricsPanel, toggleQueuePanel } from "$lib/stores/ui/panels.store";
    import { toggleMiniPlayer } from "$lib/stores/ui/miniPlayer.store";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import { theme } from "$lib/stores/ui/theme.store";
    import { settingsStore } from "$lib/stores/settings/settings.store";
    import { hiddenButtons } from "$lib/config/shownButtons";
    import PlayerPlaylistButton from "$lib/components/player/PlayerPlaylistButton.svelte";
    import TrackFixPopin from "$lib/components/tags/TrackFixPopin.svelte";
    import { eventToBinding, findAction, resolveShortcuts, type ShortcutAction } from "$lib/config/shortcuts";
    import { CHAINE, TEINTE, dsdLabel, isDsd, isTranscoded, minutesSeconds, pipelineMode, readableRate } from "$lib/utils/audioChain";
    import { isCueTrack, splitPath } from "$lib/utils/trackPath";
    import { dateToYear } from "$lib/utils/date";

    const isAdmin = $derived(page.data.me?.user.role === "admin");

    // ─── Lecteur réduit : la carte se retire vers la gauche, une vignette reste ───
    const reduit = $derived($settingsStore.player_collapsed === "true");
    // Boutons masqués dans Apparence › Boutons affichés (#61)
    const masques = $derived(hiddenButtons($settingsStore.hidden_buttons));
    // Pendant le glissement, le dock masque ce qui dépasse (les menus débordent sinon).
    let glissement = $state(false);
    function basculerReduit() {
        glissement = true;
        setTimeout(() => (glissement = false), motion(420));
        settingsStore.set("player_collapsed", reduit ? "false" : "true");
    }

    const media = $derived($player.media);
    const track = $derived(media ? null : ($player.queue[$player.index] ?? null));
    const aime = $derived(!!track && $liked.paths.has(track.path));
    const episode = $derived(media?.kind === "episode");
    const hasTrack = $derived(!!track || (!!media && media.kind !== "radio"));
    const isPlaying = $derived($player.playing);
    // Le son n'est pas encore là (flux qui arrive)
    const enAttente = $derived(isPlaying && $player.buffering);
    const duration = $derived($playerTime.duration);
    const position = $derived($playerTime.position);
    const percent = $derived(duration > 0 ? Math.min(100, Math.max(0, (position / duration) * 100)) : 0);

    // Chapitres de l'épisode : repères sur la barre, chapitre en cours sous le titre.
    const listeChapitres = $derived(episode ? $chapters.list : []);

    // ─── Fiche du morceau : titre, artiste, album et année mènent quelque part ───
    const lib = $derived($player.libraryId);
    const albumLink = $derived(track?.album_id && lib ? `/library/${lib}/albums/${track.album_id}` : null);
    const artistLink = $derived(track?.library_artist_id && lib ? `/library/${lib}/artists/${track.library_artist_id}` : null);
    const annee = $derived(dateToYear(track?.year));
    const yearLink = $derived(annee && lib ? `/library/${lib}/years?year=${annee}` : null);
    // Le genre suit l'année (« 2012 · Rock ») et ouvre sa page, comme l'année (#61).
    const genre = $derived(track?.genre?.trim() || null);
    const genreLink = $derived(genre && lib ? `/library/${lib}/genres/${encodeURIComponent(genre)}` : null);

    // Sans artiste ni album dans ses tags, l'import le range sous « Unknown Artist » / « Unknown ».
    const sansTags = $derived(
        isAdmin && !!lib && !!track?.path && !isCueTrack(track.path) && (!track.artist?.trim() || track.artist === "Unknown Artist" || !track.album?.trim() || track.album === "Unknown"),
    );
    function corrigerTags() {
        if (!track || !lib) return;
        popinStore.open($t("track_fix.title"), TrackFixPopin, { path: track.path, libraryId: lib, thumbnail: track.thumbnail_path }, { size: "lg", icon: "material-symbols:edit-note-outline-rounded", flush: true });
    }

    // ─── Ligne d'état ───
    const dsd = $derived(isDsd(track?.audio_format));
    const transcode = $derived(track ? isTranscoded(track) : false);
    const format = $derived(!track ? null : dsd ? dsdLabel(track.sample_rate) : ((track.audio_format ?? track.extension)?.toUpperCase() ?? null));
    const frequence = $derived(track?.sample_rate ? readableRate(track.sample_rate, $lang) : null);
    // « 16 bit · 44,1 kHz » ; le DSD n'a qu'une fréquence.
    const qualite = $derived([track?.bits_per_sample && !dsd ? `${track.bits_per_sample} bit` : null, frequence].filter(Boolean).join(" · "));
    const debitTaille = $derived(
        [track?.bitrate ? `${track.bitrate} kbit/s` : null, track?.size ? $t("player.size_mb").replace("{n}", String(Math.round(track.size / 1024 / 1024))) : null]
            .filter(Boolean)
            .join(" · "),
    );
    // Économie de données (Réglages › Général) : le flux est de l'AAC à ce débit.
    const economie = $derived($settingsStore.stream_quality && track ? lossyBitrate() : 0);
    const chaine = $derived.by(() => {
        const m = pipelineMode(track);
        return m ? CHAINE[m] : null;
    });
    let showPipelinePopover = $state(false);

    const cheminDecoupe = $derived(splitPath(track?.path ?? ""));
    // Le dossier du morceau dans l'explorateur de la bibliothèque
    const folderLink = $derived(lib && cheminDecoupe.dossier ? `/library/${lib}/folders?path=${encodeURIComponent(cheminDecoupe.dossier.replace(/[\\/]$/, ""))}` : null);

    // Marque LTR : le chemin tronqué par la gauche garde ses « \ » à leur place.
    const MARQUE = "‎";

    const pastille = "shrink-0 h-5.5 px-2 flex items-center gap-1.5 rounded-full whitespace-nowrap text-[10.5px] font-semibold border";
    // Service actif : pastille verte, voyant allumé.
    const voyant = "w-1.5 h-1.5 rounded-full bg-current shadow-[0_0_6px_currentColor]";
    const pastilleCliquable = "cursor-pointer transition-colors hover:border-current/50";

    let copie = $state(false);
    async function copyPath() {
        if (!track) return;
        try {
            await navigator.clipboard.writeText(track.path);
            copie = true;
            setTimeout(() => (copie = false), 1500);
        } catch {
            // presse-papiers refusé (contexte non sécurisé) : rien à copier
        }
    }

    const libelleRepetition = $derived(
        $player.repeat === "one" ? $t("player.repeat_one") : $player.repeat === "all" ? $t("player.repeat_all") : $t("player.repeat_off"),
    );

    // ─── Raccourcis clavier hors des champs de saisie (« ? » pour la liste) ───
    let muted: number | null = null;
    function toggleMute() {
        if (muted === null) {
            muted = $player.volume;
            player.setVolume(0);
        } else {
            player.setVolume(muted || 0.8);
            muted = null;
        }
    }

    // Touches réglables (Réglages › Raccourcis, 0.4) ; les autres restent fixes.
    const raccourcis = $derived(resolveShortcuts($settingsStore.shortcuts));

    function onKey(event: KeyboardEvent) {
        const target = event.target as HTMLElement;
        if (["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName) || target.isContentEditable || target.getAttribute?.("role") === "slider") return;

        const playing = !!(track || media);
        const reglables: Partial<Record<ShortcutAction, () => void>> = {
            playPause: () => playing && player.toggle(),
            seekForward: () => player.seek($playerTime.position + 10),
            seekBackward: () => player.seek(Math.max(0, $playerTime.position - 10)),
            next: () => player.next(),
            previous: () => player.previous(),
            volumeUp: () => player.setVolume($player.volume + 0.05),
            volumeDown: () => player.setVolume($player.volume - 0.05),
            mute: toggleMute,
            toggleMini: () => toggleMiniPlayer(),
            openSettings: () => goto("/account/settings/general"),
        };
        const binding = eventToBinding(event);
        const reglable = binding ? findAction(raccourcis, binding) : undefined;
        // La recherche est tenue par la barre du haut
        if (reglable && reglable !== "search") {
            event.preventDefault();
            reglables[reglable]?.();
            return;
        }
        if (event.ctrlKey || event.metaKey || event.altKey) return;

        const actions: Record<string, () => void> = {
            l: () => track && liked.toggle(track.path),
            s: () => player.toggleShuffle(),
            r: () => player.cycleRepeat(),
            q: toggleQueuePanel,
            p: toggleLyricsPanel,
            t: () => theme.cycle(),
            "?": () => popinStore.open($t("server.shortcuts"), ShortcutsHelp, {}, { icon: "lucide:keyboard" }),
        };
        const action = actions[event.key.length === 1 ? event.key.toLowerCase() : event.key];
        if (action) {
            event.preventDefault();
            action();
        }
    }

    const ib = "relative w-9.5 h-9.5 shrink-0 flex items-center justify-center rounded-full cursor-pointer transition-colors text-(--lc-ic) hover:text-(--lc-ic-fort) hover:bg-(--lc-survol)";
    const actif = "text-(--lc-acc)! after:absolute after:bottom-0.75 after:left-1/2 after:-ml-[1.5px] after:w-0.75 after:h-0.75 after:rounded-full after:bg-current";
    const gros = "w-11 h-11 shrink-0 flex items-center justify-center rounded-full cursor-pointer transition-colors text-(--lc-ic-fort) hover:bg-(--lc-survol)";
</script>

<svelte:window onkeydown={onKey} />

<!-- Info cliquable quand elle mène à une fiche. -->
{#snippet info(texte: string, classes: string, cible: string | null)}
    {#if cible}
        <button type="button" class="{classes} min-w-0 truncate text-left cursor-pointer hover:underline underline-offset-3" title={texte} onclick={() => goto(cible)}>{texte}</button>
    {:else}
        <span class="{classes} min-w-0 truncate" title={texte}>{texte}</span>
    {/if}
{/snippet}

<!-- Dock repliable : sa hauteur glisse à zéro (grille 1fr → 0fr) pendant que la carte se
     retire vers la gauche ; la vignette prend le relais en bas à gauche. -->
<div class="dock-lecteur shrink-0 grid {reduit ? 'replie' : ''}">
<div class="min-h-0 {reduit || glissement ? 'overflow-hidden' : ''}">
<div class="px-2.5 pt-1.5 pb-2.5" inert={reduit}>
    <!-- Pas d'overflow-hidden : les menus (sortie, chaîne audio, vitesse…) débordent vers le haut. -->
    <div class="lecteur relative rounded-[18px]" style:--lh={$couleurMorceau.h} style:--ls={$couleurMorceau.s}>
        <!-- Réduire : en haut à droite de la carte -->
        <button type="button" onclick={basculerReduit}
                class="absolute top-1.5 right-1.5 z-10 w-6 h-6 rounded-md flex items-center justify-center cursor-pointer
                       text-(--lc-ic) hover:text-(--lc-ic-fort) hover:bg-(--lc-survol) transition-colors"
                title={$t("server.player_collapse")} aria-label={$t("server.player_collapse")}>
            <Icon icon="lucide:minimize-2" width="15" />
        </button>
        {#if media?.kind === "radio"}
            <RadioPlayerBar {ib} {gros} />
        {:else}
            <div
                class="grid grid-cols-[minmax(220px,1fr)_minmax(300px,1.4fr)_minmax(max-content,1fr)] items-center gap-7 max-[1250px]:gap-5 h-23 pl-2 pr-5
                       max-lg:grid-cols-[minmax(0,1fr)_auto] max-lg:h-auto max-lg:py-3 max-lg:gap-x-3 max-lg:gap-y-2"
            >
                <!-- Pochette et titres -->
                <div class="flex items-center gap-4 min-w-0">
                    {#if hasTrack}
                        <div class="relative shrink-0">
                            <div class="lecteur-pochette w-19 h-19 rounded-xl overflow-hidden bg-(--lc-survol)">
                                {#if track}
                                    <ImgZoom path={track.thumbnail_path ?? ""}>
                                        <CoverImg path={track.thumbnail_path} alt={track.title} class="w-19 h-19" />
                                    </ImgZoom>
                                {:else if media?.image}
                                    <ImgZoom src={media.image}><img src={media.image} alt="" class="w-19 h-19 object-cover" /></ImgZoom>
                                {:else}
                                    <span class="w-full h-full flex items-center justify-center text-(--lc-mu)">
                                        <Icon icon={media?.kind === "file" ? "material-symbols-light:audio-file-outline-rounded" : "material-symbols-light:podcasts-rounded"} width="34" />
                                    </span>
                                {/if}
                            </div>
                            <!-- Pastille de lecture, détourée de la couleur du lecteur. -->
                            {#if isPlaying}
                                <span class="absolute -bottom-0.5 -right-0.5 w-3 h-3 rounded-full bg-emerald-500 ring-2 ring-white dark:ring-[#141816]"></span>
                            {/if}
                        </div>
                        <div class="min-w-0 flex flex-col gap-0.75 leading-tight">
                            {#if track}
                                {@render info(track.title, "text-[17px] font-bold tracking-[-0.01em] text-(--lc-tx)", albumLink)}
                                <span class="flex items-center gap-1 min-w-0 text-sm font-medium text-(--lc-tx2) whitespace-nowrap">
                                    {#if track.artist}{@render info(track.artist, "text-(--lc-acc) shrink-0 max-w-[75%]", artistLink)}{/if}
                                    {#if track.album}
                                        <span class="shrink-0 text-(--lc-mu)">·</span>
                                        {@render info(track.album, "text-(--lc-mu)", albumLink)}
                                    {/if}
                                    {#if sansTags}
                                        <!-- Tags absents : un crayon ouvre la correction, suggestions du dossier à l'appui. -->
                                        <button type="button" onclick={corrigerTags} title={$t("track_fix.open")} aria-label={$t("track_fix.open")}
                                                class="shrink-0 ml-0.5 w-6 h-6 rounded-md flex items-center justify-center cursor-pointer transition-colors text-amber-500 dark:text-amber-400 hover:bg-amber-500/15">
                                            <Icon icon="material-symbols:edit-outline-rounded" width="16" />
                                        </button>
                                    {/if}
                                </span>
                                {#if annee || genre}
                                    <span class="flex items-center gap-1 min-w-0 text-xs font-medium text-(--lc-mu) whitespace-nowrap">
                                        {#if annee}
                                            {#if yearLink}
                                                <button type="button" class="shrink-0 tabular-nums cursor-pointer hover:text-(--lc-tx2) hover:underline underline-offset-3"
                                                        title={$t("player.year_albums").replace("{y}", annee)} onclick={() => yearLink && goto(yearLink)}>{annee}</button>
                                            {:else}
                                                <span class="shrink-0 tabular-nums">{annee}</span>
                                            {/if}
                                        {/if}
                                        {#if annee && genre}<span class="shrink-0">·</span>{/if}
                                        {#if genre}
                                            {#if genreLink}
                                                <button type="button" class="min-w-0 truncate text-left cursor-pointer hover:text-(--lc-tx2) hover:underline underline-offset-3"
                                                        title={$t("player.genre_albums").replace("{g}", genre)} onclick={() => genreLink && goto(genreLink)}>{genre}</button>
                                            {:else}
                                                <span class="min-w-0 truncate">{genre}</span>
                                            {/if}
                                        {/if}
                                    </span>
                                {/if}
                            {:else if media}
                                {@render info(media.title, "text-[17px] font-bold tracking-[-0.01em] text-(--lc-tx)", null)}
                                {#if media.subtitle}{@render info(media.subtitle, "text-sm font-medium text-(--lc-acc)", null)}{/if}
                                {#if listeChapitres.length}
                                    {@const i = chapterAt(listeChapitres, position)}
                                    {#if i >= 0}
                                        <button type="button" class="self-start flex items-center gap-1 max-w-full min-w-0 text-xs font-medium text-(--lc-mu) cursor-pointer hover:text-(--lc-tx2)"
                                                title={$t("podcasts.chapters")} onclick={() => chapters.setOpen(true)}>
                                            <Icon icon="material-symbols-light:toc-rounded" width="15" class="shrink-0" />
                                            <span class="truncate">{listeChapitres[i].title || $t("podcasts.chapter_untitled").replace("{n}", String(i + 1))}</span>
                                        </button>
                                    {/if}
                                {/if}
                            {/if}
                        </div>
                    {:else}
                        <div class="lecteur-pochette w-19 h-19 shrink-0 rounded-xl overflow-hidden">
                            <img src="/images/no-cd.png" alt="" class="w-full h-full object-cover" />
                        </div>
                        <span class="text-sm text-(--lc-mu)">{$t("player.no_track")}</span>
                    {/if}
                </div>

                <!-- Commandes et progression -->
                <div class="justify-self-center w-full max-w-155 flex flex-col items-center gap-1.5 min-w-0 max-lg:max-w-none max-lg:col-span-2 max-lg:row-start-2">
                    <!-- Trois colonnes : la lecture reste au milieu de la barre de progression, même avec plus de boutons d'un côté. -->
                    <div class="w-full grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center">
                      <div class="flex items-center justify-end gap-1.5 min-w-0">
                        {#if track && !masques.has("player_like")}
                            <button type="button" class="favori {ib} {aime ? 'text-(--lc-acc)! hover:text-(--lc-acc)!' : ''} max-sm:hidden" title={$t("player.like")} aria-label={$t("player.like")}
                                    aria-pressed={aime} onclick={() => liked.toggle(track.path)}>
                                <Icon icon={aime ? "material-symbols-light:favorite-rounded" : "material-symbols-light:favorite-outline-rounded"} width="22" />
                            </button>
                        {/if}
                        <button type="button" class="{ib} {$player.shuffle ? actif : ''} max-sm:hidden" title={$t("player.shuffle")} aria-label={$t("player.shuffle")} aria-pressed={$player.shuffle}
                                onclick={() => player.toggleShuffle()}>
                            <Icon icon="material-symbols-light:shuffle-rounded" width="22" />
                        </button>
                        <button type="button" class="{ib} max-[1250px]:hidden" title={$t("player.back10")} aria-label={$t("player.back10")}
                                onclick={() => player.seek(Math.max(0, position - 10))}>
                            <Icon icon="material-symbols-light:replay-10-rounded" width="22" />
                        </button>
                        <button type="button" class={gros} title={$t("player.prev")} aria-label={$t("player.prev")} onclick={() => player.previous()}>
                            <Icon icon="material-symbols-light:skip-previous-rounded" width="32" />
                        </button>
                      </div>
                        <button
                            type="button"
                            class="lecteur-lecture relative w-12.5 h-12.5 mx-2 shrink-0 flex items-center justify-center rounded-full cursor-pointer
                                   bg-(--lc-play) text-(--lc-play-tx) transition-transform hover:scale-105 active:scale-95"
                            title={enAttente ? $t("player.preparing") : isPlaying ? $t("player.pause") : $t("player.play")}
                            aria-label={isPlaying ? $t("player.pause") : $t("player.play")}
                            aria-busy={enAttente}
                            onclick={() => player.toggle()}
                        >
                            <Icon icon={isPlaying ? "material-symbols-light:pause-rounded" : "material-symbols-light:play-arrow-rounded"} width="32" />
                            <LoadingRing actif={enAttente} />
                        </button>
                      <div class="flex items-center justify-start gap-1.5 min-w-0">
                        <button type="button" class={gros} title={$t("player.next")} aria-label={$t("player.next")} onclick={() => player.next()}>
                            <Icon icon="material-symbols-light:skip-next-rounded" width="32" />
                        </button>
                        <button type="button" class="{ib} max-[1250px]:hidden" title={$t("player.fwd10")} aria-label={$t("player.fwd10")}
                                onclick={() => duration && player.seek(Math.min(duration, position + 10))}>
                            <Icon icon="material-symbols-light:forward-10-rounded" width="22" />
                        </button>
                        <button type="button" class="{ib} {$player.repeat !== 'off' ? actif : ''} max-sm:hidden" title={libelleRepetition} aria-label={libelleRepetition}
                                onclick={() => player.cycleRepeat()}>
                            <Icon icon={$player.repeat === "one" ? "material-symbols-light:repeat-one-rounded" : "material-symbols-light:repeat-rounded"} width="22" />
                        </button>
                        <button type="button" class="{ib} max-[1080px]:hidden disabled:opacity-40 disabled:cursor-default" disabled={!hasTrack}
                                title={$t("player.stop")} aria-label={$t("player.stop")} onclick={() => player.stop()}>
                            <Icon icon="material-symbols-light:stop-outline-rounded" width="22" />
                        </button>
                      </div>
                    </div>
                    <div class="flex items-center gap-3 w-full font-mono text-[11px] tabular-nums text-(--lc-mu)">
                        <span class="min-w-9 text-right">{minutesSeconds(position)}</span>
                        <div class="flex-1 min-w-0">
                            <PlayerProgressBar position={percent} marks={duration ? listeChapitres.map((c) => (c.start / duration) * 100) : []}
                                               onseek={(p) => duration && player.seek((p / 100) * duration)} />
                        </div>
                        <span class="min-w-9">{minutesSeconds(duration)}</span>
                    </div>
                </div>

                <!-- Actions -->
                <div class="flex items-center justify-end gap-0.5 max-lg:col-start-2 max-lg:row-start-1">
                    {#if listeChapitres.length}
                        <ChaptersButton />
                    {/if}
                    {#if episode}
                        <PlaybackSpeedButton />
                    {/if}
                    {#if track && !masques.has("player_add_playlist")}
                        <PlayerPlaylistButton {track} class="{ib} max-sm:hidden" />
                    {/if}
                    {#if !masques.has("player_queue")}
                    <button type="button" class="{ib} {$queuePanelOpened ? actif : ''}" title={$t("player.queue")} aria-label={$t("player.queue")} aria-pressed={$queuePanelOpened}
                            onclick={toggleQueuePanel}>
                        <Icon icon="material-symbols-light:queue-music-rounded" width="22" />
                    </button>
                    {/if}
                    {#if !masques.has("player_lyrics")}
                    <button type="button" class="{ib} {$lyricsPanelOpened ? actif : ''} max-sm:hidden" title={$t("player.lyrics")} aria-label={$t("player.lyrics")} aria-pressed={$lyricsPanelOpened}
                            onclick={toggleLyricsPanel}>
                        <Icon icon="material-symbols-light:lyrics-outline-rounded" width="22" />
                    </button>
                    {/if}
                    <span class="w-px h-5.5 mx-2 shrink-0 bg-(--lc-trait) max-md:hidden"></span>
                    <PlayerSoundBar />
                </div>
            </div>
        {/if}

        <!-- ─── Ligne d'état : qualité du son · fichier · chaîne, sortie et services ─── -->
        <div class="flex items-center gap-2.5 h-8 pl-3 pr-2 rounded-b-[18px] text-[11px] text-(--lc-mu) border-t border-(--lc-statut-bd) bg-(--lc-statut)">
            {#if $player.error}
                <span class="flex-1 min-w-0 flex items-center gap-1.5 truncate text-red-600 dark:text-red-400">
                    <Icon icon="material-symbols:error-outline-rounded" width="15" class="shrink-0" /><span class="truncate">{$player.error}</span>
                </span>
            {:else if media?.kind === "radio"}
                {@const st = media.station}
                <!-- Radio : format et débit du flux, adresse de la station. -->
                <div class="shrink-0 flex items-center gap-2 whitespace-nowrap">
                    {#if st?.codec}<span class="h-5 px-1.5 flex items-center rounded-[5px] text-[10px] font-bold tracking-[0.06em] bg-(--lc-fmt-bg) text-(--lc-fmt-tx)">{st.codec}</span>{/if}
                    {#if st?.bitrate}<span class="font-mono font-medium text-(--lc-tx)">{st.bitrate} kbit/s</span>{/if}
                </div>
                {#if st}
                    <span class="w-px h-3.5 shrink-0 bg-(--lc-trait) max-md:hidden"></span>
                    <span class="flex-1 min-w-0 truncate font-mono text-[10.5px] max-md:hidden" title={st.stream_url}>{st.stream_url}</span>
                {:else}
                    <span class="flex-1"></span>
                {/if}
            {:else if track}
                <div
                    role="group"
                    aria-label={$t("player.audio_chain")}
                    class="shrink-0 flex items-center gap-2 whitespace-nowrap cursor-help"
                    onmouseenter={() => (showPipelinePopover = true)}
                    onmouseleave={() => (showPipelinePopover = false)}
                >
                    {#if format}
                        <span class="h-5 px-1.5 flex items-center rounded-[5px] text-[10px] font-bold tracking-[0.06em] bg-(--lc-fmt-bg) text-(--lc-fmt-tx)">{format}</span>
                    {/if}
                    {#if qualite}<span class="font-mono font-medium text-(--lc-tx)">{qualite}</span>{/if}
                    {#if economie}
                        <span class="font-mono text-amber-600 dark:text-amber-400" title={$t("server.stream_lossy").replace("{k}", String(economie))}>→ AAC {economie}</span>
                    {:else if transcode}<span class="font-mono text-amber-600 dark:text-amber-400">→ FLAC</span>{/if}
                    {#if debitTaille}<span class="font-mono max-[1080px]:hidden">{debitTaille}</span>{/if}
                </div>
                <!-- Le titre existe en plusieurs qualités : celle qui joue, et le choix. -->
                {#if $outputStore.target === "browser"}<PlayingVersion path={track.path} />{/if}

                <span class="w-px h-3.5 shrink-0 bg-(--lc-trait) max-md:hidden"></span>

                <div class="group/chemin flex-1 min-w-0 overflow-hidden flex items-center gap-1 font-mono text-[10.5px] max-md:hidden">
                    <button type="button" class="min-w-0 flex items-center gap-1.5 {folderLink ? 'cursor-pointer' : 'cursor-default'}" title={$t("player.open_folder")}
                            onclick={() => folderLink && goto(folderLink)}>
                        <Icon icon="material-symbols-light:folder-open-outline-rounded" width="15" class="shrink-0 group-hover/chemin:text-(--lc-tx2)" />
                        <span class="lecteur-dossier min-w-0 shrink-[999] truncate group-hover/chemin:text-(--lc-tx2)">{MARQUE + cheminDecoupe.dossier + MARQUE}</span>
                        <!-- Le dossier s'efface d'abord, le nom se tronque ensuite. -->
                        <span class="min-w-8 truncate text-(--lc-tx2)" title={cheminDecoupe.fichier}>{cheminDecoupe.fichier}</span>
                    </button>
                    <button type="button" class="shrink-0 w-5.5 h-5.5 flex items-center justify-center rounded-md cursor-pointer opacity-0 group-hover/chemin:opacity-100 focus-visible:opacity-100 hover:bg-(--lc-survol) hover:text-(--lc-tx)"
                            title={copie ? $t("player.path_copied") : $t("player.copy_path")} aria-label={$t("player.copy_path")} onclick={copyPath}>
                        <Icon icon={copie ? "material-symbols-light:check-rounded" : "material-symbols-light:content-copy-outline-rounded"} width="14" />
                    </button>
                    <!-- En pause : le morceau se ferme, le lecteur redevient inactif (0.4). -->
                    {#if !$player.playing}
                        <button type="button" class="shrink-0 w-5.5 h-5.5 flex items-center justify-center rounded-md cursor-pointer hover:text-red-500 hover:bg-(--lc-survol)"
                                title={$t("player.close_track")} aria-label={$t("player.close_track")} onclick={() => player.closeTrack()}>
                            <Icon icon="material-symbols-light:close-rounded" width="15" />
                        </button>
                    {/if}
                </div>
            {:else if media}
                <!-- Épisode ou fichier de l'appareil : sa nature, et son émission ou son dossier. -->
                <div class="flex-1 min-w-0 flex items-center gap-2 whitespace-nowrap">
                    <span class="h-5 px-1.5 flex items-center rounded-[5px] text-[10px] font-bold tracking-[0.06em] bg-(--lc-fmt-bg) text-(--lc-fmt-tx) uppercase">
                        {media.kind === "file" ? $t("server.local_file") : $t("podcasts.kicker_podcast")}
                    </span>
                    {#if media.subtitle}<span class="min-w-0 truncate">{media.subtitle}</span>{/if}
                </div>
            {:else}
                <span class="flex-1 pl-1 text-(--lc-mu2)">{$t("player.inactive")}</span>
            {/if}

            <div class="min-w-0 ml-auto flex items-center gap-1.5">
                {#if chaine && $outputStore.target === "browser" && !media}
                    <span class="{pastille} {chaine.teinte} max-sm:hidden" title={$t(chaine.desc)}>
                        <span class="w-1.5 h-1.5 rounded-full bg-current"></span>{$t(chaine.cle)}
                    </span>
                {/if}
                {#if $outputStore.target === "network" && $outputStore.selected}
                    <!-- Lecteur réseau : c'est lui qui décode, la chaîne de l'onglet ne s'applique pas. -->
                    <button type="button" class="{pastille} {TEINTE.vert} {pastilleCliquable} max-w-52 max-[1250px]:hidden"
                            title="{$t('network_player.section')} · {$outputStore.selected.ip}" onclick={() => serverPanel.set($serverPanel ? null : "network")}>
                        <Icon icon={$outputStore.selected.kind === "airplay" ? "material-symbols-light:airplay-rounded" : "material-symbols-light:cast-rounded"} width="14" class="shrink-0" />
                        <span class="truncate">{$outputStore.selected.name}</span>
                    </button>
                {:else if $outputStore.target === "local"}
                    <button type="button" class="{pastille} {TEINTE.bleu} {pastilleCliquable} max-w-44 max-[1250px]:hidden" title={$t("server.play_server")}
                            onclick={() => serverPanel.set($serverPanel ? null : "local")}>
                        <Icon icon="material-symbols-light:dns-outline-rounded" width="14" class="shrink-0" /><span class="truncate">{$t("server.server_card")}</span>
                    </button>
                {:else if hasTrack}
                    <span class="{pastille} {TEINTE.bleu} max-w-44 max-[1250px]:hidden" title={$t("player.output")}>
                        <Icon icon="material-symbols-light:computer-outline-rounded" width="14" class="shrink-0" /><span class="truncate">{$t("server.browser_output")}</span>
                    </span>
                {/if}
                {#if isAdmin}
                    <NetworkMenu {pastille} {voyant} cliquable={pastilleCliquable} />
                    <!-- Télécommande de la lecture sur le serveur, même quand le son reste dans l'onglet -->
                    <button type="button" class="shrink-0 w-6 h-6 flex items-center justify-center rounded-md cursor-pointer transition-colors hover:bg-(--lc-survol) hover:text-(--lc-tx)
                                                 {$serverPanel ? 'text-(--lc-acc)' : ''}"
                            title={$t("server.play_server")} aria-label={$t("server.play_server")} aria-pressed={!!$serverPanel}
                            onclick={() => serverPanel.set($serverPanel ? null : $outputStore.target === "network" ? "network" : "local")}>
                        <Icon icon="material-symbols-light:settings-remote-outline-rounded" width="16" />
                    </button>
                {/if}
                <StatusBar />
            </div>
        </div>

        <!-- Détail de la chaîne audio, posé sur le bord haut de la carte. -->
        {#if showPipelinePopover && track}
            <div class="absolute bottom-full left-2 mb-2 z-50 pointer-events-none">
                <PipelineInfoPopover {track} />
            </div>
        {/if}

        {#if $serverPanel && (isAdmin || $serverPanel === "network")}
            <ServerPlayerPanel admin={isAdmin} />
        {/if}
    </div>
</div>
</div>
</div>

<!-- Lecteur réduit : pochette, titre et artiste, lecture/pause, et de quoi le rouvrir. -->
{#if reduit}
    <div class="lecteur lecteur-reduit fixed left-3 bottom-3 z-40 w-[min(264px,calc(100vw-24px))] rounded-2xl overflow-hidden
                flex items-center gap-2.5 p-2 pr-1.5"
         style:--lh={$couleurMorceau.h} style:--ls={$couleurMorceau.s}
         in:fly={{ x: -80, duration: motion(300), delay: motion(180) }} out:fly={{ x: -80, duration: motion(160) }}>
        <button type="button" onclick={basculerReduit} title={$t("server.player_expand")} aria-label={$t("server.player_expand")}
                class="lecteur-pochette relative w-11 h-11 shrink-0 rounded-lg overflow-hidden bg-(--lc-survol) cursor-pointer">
            {#if track}
                <CoverImg path={track.thumbnail_path} alt={track.title} class="w-11 h-11" />
            {:else if media?.image}
                <img src={media.image} alt="" class="w-11 h-11 object-cover" />
            {:else}
                <img src="/images/no-cd.png" alt="" class="w-full h-full object-cover" />
            {/if}
        </button>
        <div class="min-w-0 flex-1 flex flex-col gap-0.5 leading-tight">
            <span class="text-[14px] font-bold text-(--lc-tx) truncate" title={track?.title ?? media?.title ?? ""}>
                {track?.title ?? media?.title ?? $t("player.no_track")}
            </span>
            {#if track?.artist || media?.subtitle}
                <span class="text-[12.5px] font-medium text-(--lc-acc) truncate">{track?.artist ?? media?.subtitle}</span>
            {/if}
        </div>
        {#if hasTrack || media}
            <button type="button" onclick={() => player.toggle()}
                    class="lecteur-lecture shrink-0 w-9 h-9 rounded-full flex items-center justify-center cursor-pointer
                           bg-(--lc-play) text-(--lc-play-tx) transition-transform hover:scale-105"
                    title={isPlaying ? $t("player.pause") : $t("player.play")} aria-label={isPlaying ? $t("player.pause") : $t("player.play")}>
                <Icon icon={isPlaying ? "mynaui:pause-solid" : "mynaui:play-solid"} width="18" />
            </button>
        {/if}
        <button type="button" onclick={basculerReduit}
                class="shrink-0 w-7 h-7 rounded-md flex items-center justify-center cursor-pointer
                       text-(--lc-ic) hover:text-(--lc-ic-fort) hover:bg-(--lc-survol) transition-colors"
                title={$t("server.player_expand")} aria-label={$t("server.player_expand")}>
            <Icon icon="lucide:maximize-2" width="15" />
        </button>
        <!-- Progression, en filet sous la vignette -->
        {#if duration > 0}
            <span class="absolute left-0 bottom-0 h-[2px] bg-(--lc-acc) transition-[width] duration-300" style:width="{percent}%"></span>
        {/if}
    </div>
{/if}

<style>
    /* Hauteur du dock : glisse de sa hauteur à zéro. */
    .dock-lecteur {
        grid-template-rows: 1fr;
        transition: grid-template-rows 380ms cubic-bezier(0.22, 1, 0.36, 1);
    }
    .dock-lecteur.replie {
        grid-template-rows: 0fr;
    }
    /* La carte se retire vers la gauche (son bord droit file vers le gauche). Les menus
       débordent vers le haut et l'ombre en bas : le découpage les laisse libres. */
    .dock-lecteur :global(.lecteur) {
        clip-path: inset(-100vh -80px -80px -100vw);
        transition: clip-path 380ms cubic-bezier(0.22, 1, 0.36, 1), opacity 300ms ease;
    }
    .dock-lecteur.replie :global(.lecteur) {
        clip-path: inset(-100vh 100% -80px -100vw);
        opacity: 0;
    }
    @media (prefers-reduced-motion: reduce) {
        .dock-lecteur, .dock-lecteur :global(.lecteur) { transition: none; }
    }
</style>
