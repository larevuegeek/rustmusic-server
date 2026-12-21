<script lang="ts">
    // Tuiles de navigation (repris de la 0.4) : l'accueil, puis les sections retenues dans
    // Apparence (`library_tabs`), dans l'ordre choisi. « En haut » seul : l'accueil et
    // les sections passent dans la rangée d'onglets, plus aucune tuile ici. Repliée, la
    // barre n'en garde que les icônes.
    //
    // En édition (menu « … ») : comme l'écran d'accueil d'un téléphone, les tuiles
    // tremblent, se glissent à leur place (souris ou doigt), se masquent par « − » et
    // reviennent du plateau par « + ». Au clavier : flèches pour déplacer, Suppr pour masquer.
    import Icon from "@iconify/svelte";
    import { flip } from "svelte/animate";
    import { goto } from "$app/navigation";
    import { page } from "$app/state";

    import { t } from "$lib/i18n/i18n";
    import { ongletCourant, rememberTab, tabLink } from "$lib/config/libraryTabs";
    import { ONGLETS_CHOISISSABLES, readPlacement, readTabs, resolveTabs } from "$lib/config/libraryLayout";
    import { settingsStore } from "$lib/stores/settings/settings.store";
    import { sidebarOpen } from "$lib/stores/ui/sidebar.store";
    import { TabDrag, switchTab } from "$lib/utils/tabOrder.svelte";

    let { libraryId, replie = false, edition = $bindable(false) }: { libraryId: number | null; replie?: boolean; edition?: boolean } = $props();

    type Tuile = { cle: string; label: string; icone: string; actif: boolean; aller: () => void };

    // Libellé long (« Исполнители ») : un cran plus petit pour tenir dans la tuile.
    const taille = (label: string) => (label.length > 9 ? "text-[11px] tracking-tighter" : "");

    const pathname = $derived(page.url.pathname);
    const ouvert = $derived(ongletCourant(pathname));
    const retenus = $derived(readTabs($settingsStore.library_tabs));

    const accueil = $derived<Tuile>({ cle: "home", label: $t("nav.home"), icone: "material-symbols:home-outline-rounded", actif: pathname === "/account", aller: () => nav("/account") });

    const tuiles = $derived.by((): Tuile[] => {
        if (readPlacement($settingsStore.library_tabs_position) === "top") return [];
        const id = libraryId;
        // Sans bibliothèque, seules les playlists (au profil) restent atteignables.
        const onglets = resolveTabs(retenus).filter((o) => id != null || o.key === "playlists");
        return [
            accueil,
            ...onglets.map((o) => ({
                cle: o.key,
                label: $t(o.labelKey),
                icone: o.icon,
                actif: ouvert === o.key,
                aller: () => {
                    if (id != null) rememberTab(id, o.key);
                    nav(id == null ? "/playlists" : tabLink(id, o.key));
                },
            })),
        ];
    });

    function nav(path: string) {
        goto(path);
        sidebarOpen.set(false);
    }

    // ─── Édition ───
    const drag = new TabDrag("data-tuile");
    const ordre = $derived(drag.brouillon ?? retenus);
    const enEdition = $derived(resolveTabs(ordre));
    const masquees = $derived(ONGLETS_CHOISISSABLES.filter((o) => !ordre.includes(o.key)));
    $effect(() => drag.stop);

    // Échap ferme l'édition d'où qu'on soit.
    $effect(() => {
        if (!edition) return;
        const echap = (e: KeyboardEvent) => e.key === "Escape" && (edition = false);
        window.addEventListener("keydown", echap);
        return () => window.removeEventListener("keydown", echap);
    });
</script>

{#if edition && !replie && tuiles.length > 0}
    <div class="flex flex-col gap-2.5" role="group" aria-label={$t("sidebar.edit_tiles")}>
        <p class="text-[11px] leading-snug text-(--sb-mu)">{$t("sidebar.edit_tiles_hint")}</p>
        <div class="grid grid-cols-3 gap-1.5">
            <!-- L'accueil reste en tête : il ne se déplace ni ne se masque. -->
            <div class="tuile-fixe h-16.5 px-1 flex flex-col items-center justify-center gap-1 rounded-xl border text-xs font-semibold
                        bg-(--sb-s1) border-(--sb-bd) text-(--sb-mu)" title={$t("sidebar.edit_tiles_home")}>
                <Icon icon={accueil.icone} width="22" class="sb-icone" />
                <span class="max-w-full truncate">{accueil.label}</span>
            </div>
            {#each enEdition as onglet, i (onglet.key)}
                {@const seule = ordre.length === 1}
                <div class="relative" animate:flip={{ duration: 220 }}>
                    <button
                        type="button"
                        data-tuile={onglet.key}
                        class="tuile-edition w-full h-16.5 px-1 flex flex-col items-center justify-center gap-1 rounded-xl border text-xs font-semibold
                               touch-none select-none cursor-grab active:cursor-grabbing transition-[box-shadow,transform,opacity]
                               bg-(--sb-s1) border-(--sb-bd2) text-(--sb-tx)
                               {drag.glisse === onglet.key ? 'tuile-glissee scale-105 shadow-xl shadow-black/40 opacity-95 z-10' : ''}"
                        style="--tremble-retard: {(i % 3) * -90}ms"
                        onpointerdown={(e) => drag.debut(e, onglet.key)}
                        onkeydown={(e) => drag.clavier(e, onglet.key)}
                        aria-label={$t("sidebar.edit_tile_move", { name: $t(onglet.labelKey) })}
                    >
                        <Icon icon={onglet.icon} width="22" class="sb-icone" />
                        <span class="max-w-full truncate {taille($t(onglet.labelKey))}">{$t(onglet.labelKey)}</span>
                    </button>
                    {#if !seule}
                        <button
                            type="button"
                            class="absolute -top-1.5 -left-1.5 z-20 w-5 h-5 rounded-full flex items-center justify-center cursor-pointer
                                   bg-(--sb-tx) text-(--sb-bg) shadow-md hover:scale-110 transition-transform"
                            onpointerdown={(e) => e.stopPropagation()}
                            onclick={() => switchTab(onglet.key)}
                            aria-label={$t("sidebar.edit_tile_hide", { name: $t(onglet.labelKey) })}
                            title={$t("sidebar.edit_tile_hide", { name: $t(onglet.labelKey) })}
                        >
                            <Icon icon="material-symbols:remove-rounded" width="14" />
                        </button>
                    {/if}
                </div>
            {/each}
        </div>

        {#if masquees.length > 0}
            <!-- Plateau des sections masquées : « + » les remet à leur place. -->
            <div class="flex flex-col gap-1.5 rounded-xl p-2 border border-dashed border-(--sb-bd2)">
                <span class="text-[10px] font-semibold uppercase tracking-wider text-(--sb-mu)">{$t("sidebar.edit_tiles_hidden")}</span>
                <div class="grid grid-cols-3 gap-1.5">
                    {#each masquees as onglet (onglet.key)}
                        <button
                            type="button"
                            class="relative h-12 px-1 flex flex-col items-center justify-center gap-0.5 rounded-lg border cursor-pointer text-[11px] font-semibold
                                   bg-transparent border-(--sb-bd) text-(--sb-mu) hover:text-(--sb-tx) hover:border-(--sb-bd2) transition-colors"
                            onclick={() => switchTab(onglet.key)}
                            aria-label={$t("sidebar.edit_tile_show", { name: $t(onglet.labelKey) })}
                            title={$t("sidebar.edit_tile_show", { name: $t(onglet.labelKey) })}
                        >
                            <span class="absolute -top-1.5 -left-1.5 w-4.5 h-4.5 rounded-full flex items-center justify-center bg-(--sb-g) text-white shadow">
                                <Icon icon="material-symbols:add-rounded" width="13" />
                            </span>
                            <Icon icon={onglet.icon} width="17" />
                            <span class="max-w-full truncate {taille($t(onglet.labelKey))}">{$t(onglet.labelKey)}</span>
                        </button>
                    {/each}
                </div>
            </div>
        {/if}

        <button
            type="button"
            class="h-9 rounded-lg flex items-center justify-center gap-1.5 cursor-pointer text-xs font-bold transition-colors
                   bg-(--sb-gbg) border border-(--sb-gbd) text-(--sb-g) hover:brightness-110"
            onclick={() => (edition = false)}
        >
            <Icon icon="material-symbols:check-rounded" width="16" />
            {$t("sidebar.edit_tiles_done")}
        </button>
    </div>
{:else if tuiles.length > 0}
<nav class="grid {replie ? 'grid-cols-[48px] gap-1.5 justify-center' : 'grid-cols-3 gap-1.5'}">
    {#each tuiles as tuile (tuile.cle)}
        <button
            type="button"
            class="flex flex-col items-center justify-center gap-1 rounded-xl border cursor-pointer transition-colors
                   text-xs font-semibold {replie ? 'w-12 h-12' : 'h-16.5 px-1'}
                   {tuile.actif
                     ? 'bg-(--sb-gbg) border-(--sb-gbd) text-(--sb-g)'
                     : 'bg-(--sb-s1) border-(--sb-bd) text-(--sb-tx2) hover:border-(--sb-bd2) hover:text-(--sb-tx)'}"
            onclick={tuile.aller}
            title={tuile.label}
            aria-current={tuile.actif ? "page" : undefined}
        >
            <Icon icon={tuile.icone} width="22" class="sb-icone" />
            {#if !replie}
                <span class="max-w-full truncate {taille(tuile.label)}">{tuile.label}</span>
            {/if}
        </button>
    {/each}
</nav>
{/if}

<style>
    /* Le tremblement des tuiles en édition, décalé d'une colonne à l'autre. */
    .tuile-edition:not(.tuile-glissee) {
        animation: tremble 0.32s ease-in-out infinite alternate;
        animation-delay: var(--tremble-retard, 0ms);
    }
    @keyframes tremble {
        from { transform: rotate(-1.1deg); }
        to { transform: rotate(1.1deg); }
    }
    @media (prefers-reduced-motion: reduce) {
        .tuile-edition:not(.tuile-glissee) { animation: none; }
    }
</style>
