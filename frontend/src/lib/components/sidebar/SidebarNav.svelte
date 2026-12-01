<script lang="ts">
    // Tuiles de navigation (repris de la 0.4) : l'accueil, puis les sections retenues dans
    // Apparence (`library_tabs`), dans l'ordre de référence. « En haut » seul : l'accueil et
    // les sections passent dans la rangée d'onglets, plus aucune tuile ici. Repliée, la
    // barre n'en garde que les icônes.
    import Icon from "@iconify/svelte";
    import { goto } from "$app/navigation";
    import { page } from "$app/state";

    import { t } from "$lib/i18n/i18n";
    import { ongletCourant, rememberTab, tabLink } from "$lib/config/libraryTabs";
    import { readPlacement, readTabs, resolveTabs } from "$lib/config/libraryLayout";
    import { settingsStore } from "$lib/stores/settings/settings.store";
    import { sidebarOpen } from "$lib/stores/ui/sidebar.store";

    let { libraryId, replie = false }: { libraryId: number | null; replie?: boolean } = $props();

    type Tuile = { cle: string; label: string; icone: string; actif: boolean; aller: () => void };

    const pathname = $derived(page.url.pathname);
    const ouvert = $derived(ongletCourant(pathname));

    const tuiles = $derived.by((): Tuile[] => {
        if (readPlacement($settingsStore.library_tabs_position) === "top") return [];
        const accueil: Tuile = { cle: "home", label: $t("nav.home"), icone: "material-symbols:home-outline-rounded", actif: pathname === "/account", aller: () => nav("/account") };
        const id = libraryId;
        // Sans bibliothèque, seules les playlists (au profil) restent atteignables.
        const onglets = resolveTabs(readTabs($settingsStore.library_tabs)).filter((o) => id != null || o.key === "playlists");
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
</script>

{#if tuiles.length > 0}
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
                <span class="max-w-full truncate">{tuile.label}</span>
            {/if}
        </button>
    {/each}
</nav>
{/if}
