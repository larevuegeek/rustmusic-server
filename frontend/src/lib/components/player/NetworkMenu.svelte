<script lang="ts">
    // Pastille « Réseau » de la ligne d'état du lecteur (repris de la 0.4) : ses icônes disent
    // ce qui est actif, son menu bascule lecteurs UPnP, AirPlay et partage DLNA du serveur.
    // Ce sont des réglages du serveur : la pastille n'est proposée qu'aux administrateurs.
    import Icon from "@iconify/svelte";
    import { goto } from "$app/navigation";
    import { scale } from "svelte/transition";

    import { t } from "$lib/i18n/i18n";
    import { outputStore } from "$lib/stores/audio/output.store";
    import { TEINTE } from "$lib/utils/audioChain";
    import { motion } from "$lib/utils/motion";
    import { closeOnOutside } from "$lib/utils/portal";

    let { pastille, voyant, cliquable }: { pastille: string; voyant: string; cliquable: string } = $props();

    let ouvert = $state(false);
    let menuEl: HTMLElement | null = $state(null);
    let dlnaBascule = $state(false);

    const lecteurs = $derived($outputStore.families?.upnp ?? false);
    const airplay = $derived($outputStore.families?.airplay ?? false);
    const partage = $derived($outputStore.dlna?.running ?? false);
    const choisi = $derived($outputStore.target === "network" ? $outputStore.selected : null);

    const ICONE_LECTEURS = "material-symbols-light:cast-rounded";
    const ICONE_AIRPLAY = "material-symbols-light:airplay-rounded";
    const ICONE_PARTAGE = "material-symbols-light:folder-shared-outline-rounded";

    // Détail au survol, une ligne par service actif.
    const resume = $derived(
        [
            lecteurs && $t("network_player.pill_upnp"),
            airplay && $t("network_player.pill_airplay"),
            partage && `${$t("network_player.pill_dlna")}${$outputStore.dlna?.url ? `\n${$outputStore.dlna.url}` : ""}`,
        ]
            .filter(Boolean)
            .join("\n"),
    );

    /** État d'une famille de lecteurs : lecture en cours dessus, activée, ou coupée. */
    function statusLabel(kind: "upnp" | "airplay", actif: boolean): string {
        if (!actif) return $t("network_player.menu_off");
        if (choisi?.kind === kind) return $t("network_player.menu_playing_on").replace("{name}", choisi.name);
        return $t("network_player.menu_ready");
    }

    async function toggleSharing() {
        if (dlnaBascule) return;
        dlnaBascule = true;
        await outputStore.toggleDlna();
        dlnaBascule = false;
    }

    $effect(() => {
        if (!ouvert) return;
        return closeOnOutside(() => [menuEl], () => (ouvert = false), menuEl?.ownerDocument);
    });
</script>

<!-- Visible si un service tourne ; reste ouvert le temps de tout couper depuis le menu. -->
{#if lecteurs || airplay || partage || ouvert}
    <!-- Sans `relative` : le menu se cale sur le bord haut de la carte du lecteur. -->
    <div bind:this={menuEl}>
        <button
            type="button"
            class="{pastille} {TEINTE.vert} {cliquable} {ouvert ? 'border-current/50' : ''}"
            title={resume}
            aria-expanded={ouvert}
            onclick={() => (ouvert = !ouvert)}
        >
            {#if lecteurs}<Icon icon={ICONE_LECTEURS} width="14" class="shrink-0" />{/if}
            {#if airplay}<Icon icon={ICONE_AIRPLAY} width="14" class="shrink-0" />{/if}
            {#if partage}<span class={voyant}></span>{/if}
            {$t("network_player.pill_network")}
        </button>

        {#if ouvert}
            <div
                class="absolute bottom-full right-2 mb-2 z-50 w-96 max-w-[calc(100vw-1.5rem)] p-1.5 rounded-[16px] border
                       bg-(--lc-menu) border-(--lc-menu-bd) shadow-[0_18px_40px_rgba(0,0,0,0.35)] text-(--lc-tx)"
                transition:scale={{ duration: motion(120), start: 0.97 }}
            >
                <div class="flex items-center gap-2 px-2.5 pt-2 pb-1">
                    <Icon icon="material-symbols-light:lan-outline-rounded" width="18" class="shrink-0 text-(--lc-mu)" />
                    <p class="flex-1 text-[13px] font-bold">{$t("network_player.pill_network")}</p>
                </div>

                {#snippet ligne(icone: string, titre: string, statut: string, actif: boolean, vivant: boolean, basculer: () => void, occupe = false)}
                    <div
                        role="switch"
                        tabindex="0"
                        aria-checked={actif}
                        aria-label={titre}
                        aria-disabled={occupe}
                        class="flex items-center gap-3 px-2.5 py-2 rounded-[12px] cursor-pointer transition-colors
                               {vivant ? 'bg-(--lc-ok)/10 hover:bg-(--lc-ok)/14' : 'hover:bg-(--lc-survol)'}"
                        onclick={() => !occupe && basculer()}
                        onkeydown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), !occupe && basculer())}
                    >
                        <span class="w-9 h-9 shrink-0 flex items-center justify-center rounded-[10px] transition-colors
                                     {actif ? 'bg-(--lc-ok)/15 text-(--lc-ok)' : 'bg-(--lc-survol) text-(--lc-mu)'}">
                            <Icon icon={icone} width="20" />
                        </span>
                        <span class="min-w-0 flex-1 leading-[1.25]">
                            <span class="block truncate text-[13px] font-semibold {actif ? '' : 'text-(--lc-mu)'}">{titre}</span>
                            <span class="flex items-center gap-1.5 text-[11.5px] {vivant ? 'text-(--lc-ok-tx)' : 'text-(--lc-mu)'}">
                                {#if vivant}<span class="w-1.5 h-1.5 shrink-0 rounded-full bg-(--lc-ok) shadow-[0_0_6px_var(--lc-ok)]"></span>{/if}
                                <span class="truncate">{statut}</span>
                            </span>
                        </span>
                        <!-- Interrupteur dessiné : la ligne entière bascule -->
                        <span aria-hidden="true"
                              class="relative w-8.5 h-5 shrink-0 rounded-full transition-colors {actif ? 'bg-(--lc-ok)' : 'bg-(--lc-rail)'} {occupe ? 'opacity-40' : ''}">
                            <span class="absolute top-0.75 left-0.75 w-3.5 h-3.5 rounded-full bg-white shadow-[0_1px_3px_rgba(0,0,0,0.4)] transition-transform
                                         {actif ? 'translate-x-3.5' : ''}"></span>
                        </span>
                    </div>
                {/snippet}

                <p class="px-2.5 pt-2.5 pb-1 text-[10.5px] font-bold uppercase tracking-[0.08em] text-(--lc-mu)">{$t("network_player.menu_send")}</p>
                {@render ligne(ICONE_LECTEURS, $t("network_player.menu_players"), statusLabel("upnp", lecteurs), lecteurs, choisi?.kind === "upnp", () => outputStore.setFamily("upnp", !lecteurs))}
                {@render ligne(ICONE_AIRPLAY, $t("network_player.menu_airplay"), statusLabel("airplay", airplay), airplay, choisi?.kind === "airplay", () => outputStore.setFamily("airplay", !airplay))}

                {#if $outputStore.dlna}
                    <p class="px-2.5 pt-2.5 pb-1 text-[10.5px] font-bold uppercase tracking-[0.08em] text-(--lc-mu)">{$t("network_player.menu_share_group")}</p>
                    {@render ligne(
                        ICONE_PARTAGE,
                        $t("network_player.menu_share"),
                        partage ? `${$t("network_player.menu_online")} · ${$outputStore.dlna.url?.replace(/^https?:\/\//, "").replace(/\/.*$/, "") ?? ""}` : $t("network_player.menu_off"),
                        partage,
                        partage,
                        toggleSharing,
                        dlnaBascule,
                    )}
                {/if}

                <button
                    type="button"
                    class="mt-1.5 w-full flex items-center justify-center gap-2 h-9 rounded-[12px] border border-(--lc-menu-bd) cursor-pointer
                           text-[12.5px] font-semibold text-(--lc-mu) hover:text-(--lc-tx) hover:bg-(--lc-survol) transition-colors"
                    onclick={() => { ouvert = false; goto("/account/settings/network"); }}
                >
                    <Icon icon="material-symbols-light:settings-outline-rounded" width="17" class="shrink-0" />
                    {$t("network_player.menu_settings")}
                    <Icon icon="material-symbols-light:arrow-forward-rounded" width="15" class="shrink-0" />
                </button>
            </div>
        {/if}
    </div>
{/if}
