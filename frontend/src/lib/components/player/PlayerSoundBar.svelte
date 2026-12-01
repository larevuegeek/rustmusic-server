<script lang="ts">
    // Sortie, sourdine et volume du lecteur (repris de la 0.4). La sortie peut être cet
    // onglet, la carte son du serveur (administrateurs) ou un appareil du réseau.
    import Icon from "@iconify/svelte";
    import { goto } from "$app/navigation";
    import { page } from "$app/state";
    import { scale } from "svelte/transition";

    import { t } from "$lib/i18n/i18n";
    import { player } from "$lib/stores/player/player.store";
    import { outputStore, type NetworkRenderer } from "$lib/stores/audio/output.store";
    import { motion } from "$lib/utils/motion";
    import { closeOnOutside } from "$lib/utils/portal";

    const isAdmin = $derived(page.data.me?.user.role === "admin");

    // Le store fait foi (0–1) : les raccourcis clavier le changent aussi. Affiché en %.
    const value = $derived(Math.round($player.volume * 100));
    const isMuted = $derived(value === 0);
    let previousValue = 80;

    let showDevices = $state(false);
    let menuEl: HTMLElement | null = $state(null);
    let busy = $state<string | null>(null);

    const cible = $derived($outputStore.target);
    const distant = $derived(cible === "network" ? $outputStore.selected : null);
    // Désactivés par défaut : sans le réglage, rien ne part sur le réseau
    const reseauActif = $derived(!!$outputStore.families && ($outputStore.families.upnp || $outputStore.families.airplay));
    // Seuls les morceaux de la bibliothèque partent vers le serveur : pas une radio ni un fichier de l'appareil
    const envoyable = $derived(!$player.media && $player.index >= 0);

    // Première ouverture du menu : on cherche les lecteurs réseau.
    $effect(() => {
        if (reseauActif && showDevices && !$outputStore.searched && !$outputStore.searching) outputStore.discover();
    });

    $effect(() => {
        if (!showDevices) return;
        return closeOnOutside(() => [menuEl], () => (showDevices = false), menuEl?.ownerDocument);
    });

    function setVolume(v: number) {
        player.setVolume(v / 100);
    }

    function toggleMute() {
        if (isMuted) setVolume(previousValue > 0 ? previousValue : 80);
        else {
            previousValue = value;
            setVolume(0);
        }
    }

    async function choose(action: () => Promise<unknown>, key: string) {
        busy = key;
        await action();
        busy = null;
        showDevices = false;
    }

    const networkIcon = (r: NetworkRenderer | null) => (r?.kind === "airplay" ? "material-symbols-light:airplay-rounded" : "material-symbols-light:cast-rounded");

    const bouton = "w-9.5 h-9.5 shrink-0 flex items-center justify-center rounded-full cursor-pointer transition-colors";
</script>

{#snippet ligne(icone: string, nom: string, detail: string, choisi: boolean, desactive: boolean, key: string, action: () => Promise<unknown>)}
    <!-- Sortie choisie : le vert de l'appli, quelle que soit la pochette. -->
    <div class="relative flex items-stretch rounded-[10px] transition-colors {choisi ? 'bg-(--lc-ok)/12' : 'hover:bg-(--lc-survol)'}">
        {#if choisi}<span class="absolute left-0 top-2.5 bottom-2.5 w-0.75 rounded-r-[3px] bg-(--lc-ok)"></span>{/if}
        <button type="button" class="flex-1 min-w-0 flex items-center gap-2.5 px-2.5 py-2 text-left cursor-pointer disabled:cursor-default disabled:opacity-50"
                disabled={desactive || busy !== null} onclick={() => choose(action, key)}>
            <Icon icon={busy === key ? "material-symbols-light:progress-activity" : icone} width="20"
                  class="shrink-0 {busy === key ? 'animate-spin' : ''} {choisi ? 'text-(--lc-ok)' : 'text-(--lc-mu)'}" />
            <span class="min-w-0 flex-1 leading-[1.2]">
                <span class="block truncate text-[13px] font-semibold">{nom}</span>
                {#if detail}<span class="block truncate text-[11px] text-(--lc-mu)">{detail}</span>{/if}
            </span>
            <Icon icon="material-symbols-light:check-rounded" width="20" class="shrink-0 text-(--lc-ok) {choisi ? '' : 'invisible'}" />
        </button>
    </div>
{/snippet}

<!-- Sans `relative` : le menu se cale sur le bord haut de la carte du lecteur. -->
<div bind:this={menuEl}>
    <button
        type="button"
        class="{bouton} text-(--lc-ic) hover:text-(--lc-ic-fort) hover:bg-(--lc-survol) {showDevices || cible !== 'browser' ? 'text-(--lc-acc)!' : ''}"
        onclick={() => (showDevices = !showDevices)}
        title={distant ? `${$t("player.output")} : ${distant.name}` : cible === "local" ? `${$t("player.output")} : ${$t("server.server_card")}` : $t("player.output")}
        aria-label={$t("player.output")}
        aria-expanded={showDevices}
    >
        <Icon icon={distant ? networkIcon(distant) : cible === "local" ? "material-symbols-light:dns-outline-rounded" : "material-symbols-light:speaker-outline-rounded"} width="22" />
    </button>

    {#if showDevices}
        <div
            class="absolute bottom-full right-2 mb-2 z-50 w-100 max-w-[calc(100vw-1.5rem)] p-1.5 rounded-[14px] border
                   bg-(--lc-menu) border-(--lc-menu-bd) shadow-[0_18px_40px_rgba(0,0,0,0.35)] text-(--lc-tx)"
            transition:scale={{ duration: motion(120), start: 0.97 }}
        >
            <p class="px-2.5 pt-1.5 pb-2 text-[11px] font-bold uppercase tracking-[0.08em] text-(--lc-mu)">{$t("player.output")}</p>
            {@render ligne("material-symbols-light:computer-outline-rounded", $t("server.browser_output"), $t("server.browser_output_desc"),
                cible === "browser", false, "browser", () => outputStore.useBrowser())}
            {#if isAdmin}
                {@render ligne("material-symbols-light:dns-outline-rounded", $t("server.server_card"), envoyable ? $t("server.server_card_desc") : $t("server.send_tracks_only"),
                    cible === "local", !envoyable && cible !== "local", "local", () => outputStore.useServer())}
            {/if}

            <!-- Lecteurs réseau : la recherche part à la première ouverture. -->
            {#if !reseauActif}
                <div class="mt-1 pt-1 border-t border-(--lc-menu-bd)">
                    {#if isAdmin}
                        <button
                            type="button"
                            class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-[10px] text-left cursor-pointer text-(--lc-mu) hover:text-(--lc-tx) hover:bg-(--lc-survol)"
                            onclick={() => { showDevices = false; goto("/account/settings/network"); }}
                        >
                            <Icon icon="material-symbols-light:cast-rounded" width="18" class="shrink-0" />
                            <span class="flex-1 min-w-0 text-[12px] leading-snug">{$t("network_player.enable_hint")}</span>
                            <Icon icon="material-symbols-light:arrow-forward-rounded" width="16" class="shrink-0" />
                        </button>
                    {:else}
                        <p class="flex items-center gap-2.5 px-2.5 py-2 text-[12px] leading-snug text-(--lc-mu)">
                            <Icon icon="material-symbols-light:cast-rounded" width="18" class="shrink-0" />{$t("network_player.enable_hint")}
                        </p>
                    {/if}
                </div>
            {:else}
                <div class="mt-1 pt-1 border-t border-(--lc-menu-bd)">
                    <div class="flex items-center gap-2 px-2.5 pt-1.5 pb-1.5">
                        <p class="flex-1 text-[11px] font-bold uppercase tracking-[0.08em] text-(--lc-mu)">{$t("network_player.section")}</p>
                        <button
                            type="button"
                            class="h-6.5 px-2 flex items-center gap-1 rounded-md text-[11px] font-semibold cursor-pointer text-(--lc-mu) hover:text-(--lc-tx) hover:bg-(--lc-survol) disabled:cursor-default disabled:opacity-60"
                            disabled={$outputStore.searching}
                            onclick={() => outputStore.discover()}
                        >
                            <Icon icon="material-symbols-light:refresh-rounded" width="15" class={$outputStore.searching ? "animate-spin" : ""} />
                            {$outputStore.searching ? $t("network_player.searching") : $t("network_player.search")}
                        </button>
                    </div>
                    {#each $outputStore.renderers as r (r.id)}
                        {@render ligne(networkIcon(r), r.name, [r.kind === "airplay" ? "AirPlay" : r.manufacturer, r.model].filter(Boolean).join(" · ") || r.ip,
                            distant?.id === r.id, !envoyable && distant?.id !== r.id, r.id, () => outputStore.useRenderer(r))}
                    {:else}
                        {#if $outputStore.searched && !$outputStore.searching}
                            <p class="px-2.5 pb-2 text-[11.5px] leading-snug text-(--lc-mu)">{$t("network_player.none")}</p>
                        {/if}
                    {/each}
                </div>
            {/if}
        </div>
    {/if}
</div>

<button
    type="button"
    class="{bouton} {isMuted ? 'text-red-500/85 dark:text-red-400/85 hover:bg-(--lc-survol)' : 'text-(--lc-ic) hover:text-(--lc-ic-fort) hover:bg-(--lc-survol)'}"
    title={isMuted ? $t("player.unmute") : $t("player.mute")}
    aria-label={isMuted ? $t("player.unmute") : $t("player.mute")}
    onclick={toggleMute}
>
    <Icon
        icon={isMuted ? "material-symbols-light:no-sound-outline-rounded" : value < 50 ? "material-symbols-light:volume-down-outline-rounded" : "material-symbols-light:volume-up-outline-rounded"}
        width="28"
    />
</button>

<!-- Volume : rail épais, couleur du morceau ; la pastille reste dans le rail, même à 0. -->
<div class="group/vol relative w-30 max-[1250px]:w-22 h-5 ml-1.5 shrink-0 flex items-center max-md:hidden" title="{value} %">
    <div class="relative w-full h-1.25 group-hover/vol:h-1.5 rounded-full bg-(--lc-rail) transition-[height] duration-150">
        <div
            class="absolute inset-y-0 left-0 rounded-full {isMuted ? 'bg-red-500/60' : 'bg-(--lc-acc)'}"
            style:width="calc((100% - 12px) * {value / 100} + 6px)"
        ></div>
        <div
            class="absolute top-1/2 w-3 h-3 -mt-1.5 rounded-full bg-white shadow-[0_1px_4px_rgba(0,0,0,0.45)] pointer-events-none
                   transition-transform group-hover/vol:scale-115"
            style:left="calc((100% - 12px) * {value / 100})"
        ></div>
    </div>
    <input
        type="range"
        min="0"
        max="100"
        step="1"
        {value}
        oninput={(e) => setVolume(Number(e.currentTarget.value))}
        class="absolute inset-0 w-full h-full cursor-pointer opacity-0"
        aria-label={$t("common.volume")}
    />
</div>
