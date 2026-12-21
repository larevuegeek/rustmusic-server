<script lang="ts">
    // Réglages (0.4) : navigation à gauche (recherche, sections, version), section active à droite.
    // Sur téléphone, la navigation passe au-dessus en bande qui défile.
    import Icon from "@iconify/svelte";
    import { page } from "$app/state";
    import { afterNavigate, goto } from "$app/navigation";

    import { t, tc } from "$lib/i18n/i18n";
    import { visibleSections } from "$lib/config/settingsSections";
    import { settingsDefaults, settingsStore, type SettingKey } from "$lib/stores/settings/settings.store";
    import { rechercheReglages } from "$lib/stores/ui/settingsSearch.store";
    import { plis, plierTout } from "$lib/stores/ui/settingsFold.store";
    import VersionCard from "$lib/components/settings/VersionCard.svelte";

    let { data, children } = $props();

    const isAdmin = $derived(data.me.user.role === "admin");
    const sections = $derived(visibleSections(isAdmin));

    // Page d'où l'on vient : le retour y ramène (la 0.4 gardait la page d'avant les réglages).
    let retour = "/account";
    // À l'ouverture (chargement direct), `from` existe mais sans adresse : rien à retenir.
    afterNavigate(({ from }) => {
        if (from?.url && !from.url.pathname.startsWith("/account/settings")) {
            retour = from.url.pathname + from.url.search;
            // En arrivant de l'extérieur, la recherche repart de zéro.
            rechercheReglages.set("");
        }
    });

    const actif = $derived(page.url.pathname.split("/")[3] ?? "general");

    // Changement de section : la nouvelle page s'affiche d'un coup (un fondu partirait d'une
    // zone vide), et en haut.
    let contenu = $state<HTMLDivElement>();
    $effect(() => {
        void actif;
        if (contenu) contenu.scrollTop = 0;
    });
    const section = $derived(sections.find((s) => s.id === actif) ?? sections[0]);

    // Listes JSON : comparées une fois relues, l'ordre des clés ne compte pas comme une modification.
    const normal = (v: string) => v.trim();
    const modifiees = $derived(
        (section.cles ?? []).filter((cle: SettingKey) => normal($settingsStore[cle]) !== normal(settingsDefaults[cle])),
    );

    // « Tout replier » tant qu'une section est ouverte ; rien sous deux sections repliables.
    const pliables = $derived(Object.values($plis));
    const plier = $derived(pliables.some((r) => !r));
    const pliage = $derived(pliables.length >= 2 && !$rechercheReglages.trim());

    function restore() {
        void settingsStore.reset(modifiees);
    }

    // Mot de passe provisoire : seule la page du compte est accessible (le layout de l'application y renvoie).
    const bloque = $derived(data.me.user.must_change_password);
</script>

<div class="reglages flex max-md:flex-col h-full">
    <aside
        class="shrink-0 w-[300px] max-lg:w-[264px] max-md:w-full flex flex-col gap-3.5 max-md:gap-2.5 px-4 pt-5 pb-4 max-md:pt-3 max-md:pb-2
               bg-(--rg-aside) border-r max-md:border-r-0 max-md:border-b border-(--rg-aside-bd) md:overflow-y-auto overflow-x-hidden scrollbar-app"
    >
        <div class="shrink-0 flex items-center gap-3">
            <button
                type="button"
                class="w-10 h-10 flex items-center justify-center rounded-xl cursor-pointer transition-colors
                       bg-(--rg-champ) border border-(--rg-bd) hover:border-(--rg-bd2) text-(--rg-tx)"
                onclick={() => goto(retour)}
                aria-label={$t("settings.back")}
                title={$t("settings.back")}
            >
                <Icon icon="material-symbols:arrow-back-rounded" width="20" class="sb-icone" />
            </button>
            <h1 class="text-xl font-extrabold text-(--rg-tx)">{$t("settings.title")}</h1>
        </div>

        {#if !bloque}
            <!-- Formulaire à part, sans saisie automatique : sinon le navigateur y met l'identifiant
                 (champ texte vu avant un mot de passe) et le filtre cache tous les réglages. -->
            <form role="search" class="shrink-0" autocomplete="off" onsubmit={(e) => e.preventDefault()}>
            <label
                class="rg-field shrink-0 h-10 flex items-center gap-2.5 px-3 rounded-[10px] cursor-text
                       bg-(--rg-champ) border border-(--rg-bd) hover:border-(--rg-bd2)"
            >
                <Icon icon="material-symbols:search-rounded" width="19" class="shrink-0 text-(--rg-mu)" />
                <input
                    type="search"
                    name="settings-search"
                    autocomplete="off"
                    data-1p-ignore
                    data-lpignore="true"
                    bind:value={$rechercheReglages}
                    placeholder={$t("settings.search_placeholder")}
                    aria-label={$t("settings.search_placeholder")}
                    class="flex-1 min-w-0 bg-transparent outline-none border-0 p-0 focus:ring-0 text-sm text-(--rg-tx) placeholder:text-(--rg-ph)
                           [&::-webkit-search-cancel-button]:hidden"
                />
                {#if $rechercheReglages}
                    <button
                        type="button"
                        class="shrink-0 flex text-(--rg-mu) hover:text-(--rg-tx) cursor-pointer"
                        onclick={() => rechercheReglages.set("")}
                        aria-label={$t("settings.search_clear")}
                    >
                        <Icon icon="material-symbols:close-rounded" width="18" />
                    </button>
                {/if}
            </label>
            </form>

            <nav class="shrink-0 flex flex-col max-md:flex-row gap-0.5 max-md:gap-1 max-md:overflow-x-auto max-md:-mx-4 max-md:px-4 scrollbar-none">
                {#each sections as s (s.id)}
                    {@const estActif = s.id === actif}
                    {#if s.groupeKey}<p class="max-md:hidden px-3 pt-4 pb-1 text-[11px] font-bold uppercase tracking-[0.08em] text-(--rg-mu2)">{$t(s.groupeKey)}</p>{/if}
                    <a
                        href="/account/settings/{s.id}"
                        class="flex items-center gap-3 max-md:gap-2 px-3 py-2.25 max-md:py-2 max-md:shrink-0 rounded-[10px] leading-[1.2] transition-colors
                               {estActif ? 'bg-(--rg-gbg)' : 'hover:bg-(--rg-champ)'}"
                        aria-current={estActif ? "page" : undefined}
                    >
                        <Icon icon={s.icon} width="21" class="shrink-0 sb-icone {estActif ? 'text-(--rg-gtx)' : 'text-(--rg-mu)'}" />
                        <span class="min-w-0">
                            <span class="block text-[15px] max-md:text-sm font-semibold whitespace-nowrap {estActif ? 'text-(--rg-gtx)' : 'text-(--rg-nav)'}">{$t(s.labelKey)}</span>
                            <span class="rg-nav-sous max-md:hidden block text-xs text-(--rg-mu) truncate">{$t(s.hintKey)}</span>
                        </span>
                    </a>
                {/each}
            </nav>

            <div class="max-md:hidden contents"><VersionCard /></div>
        {/if}
    </aside>

    <div bind:this={contenu} class="flex-1 min-w-0 min-h-0 overflow-y-auto overflow-x-hidden scrollbar-app">
        {#key actif}
            <div class="rg-contenu max-w-[820px] mx-auto px-10 max-md:px-4 pt-10 max-md:pt-6 pb-15 flex flex-col gap-7">
                <header class="flex items-end max-sm:flex-col max-sm:items-start justify-between gap-5 max-sm:gap-3">
                    <div class="min-w-0">
                        <h1 class="text-[34px] max-md:text-[28px] leading-[1.2] font-extrabold tracking-[-0.02em] text-(--rg-tx)">{$t(section.labelKey)}</h1>
                        <p class="mt-1.5 text-base leading-[1.25] text-(--rg-sous)">{$t(section.descKey)}</p>
                    </div>
                    {#if modifiees.length || pliage}
                        <div class="shrink-0 flex items-center gap-2.5 text-[13px] leading-[1.2] text-(--rg-sous)">
                            {#if modifiees.length}
                            <span>
                                <b class="text-(--rg-gtx)">{modifiees.length}</b>
                                {$tc(modifiees.length, "settings.modified_one", "settings.modified_many", {}, true)}
                            </span>
                            <button
                                type="button"
                                class="h-7.5 px-3 rounded-lg border border-(--rg-off) hover:border-(--rg-bd2) cursor-pointer
                                       text-[13px] font-semibold text-(--rg-tx2) hover:text-(--rg-tx) transition-colors"
                                title={$t("settings.restore_defaults_hint")}
                                onclick={restore}
                            >
                                {$t("settings.restore_defaults")}
                            </button>
                            {/if}
                            {#if pliage}
                                <button
                                    type="button"
                                    class="flex items-center gap-1.5 h-7.5 pl-2 pr-3 rounded-lg border border-(--rg-off) hover:border-(--rg-bd2) cursor-pointer
                                           text-[13px] font-semibold text-(--rg-tx2) hover:text-(--rg-tx) transition-colors"
                                    onclick={() => plierTout(plier)}
                                >
                                    <Icon icon={plier ? "material-symbols:unfold-less-rounded" : "material-symbols:unfold-more-rounded"} width="17" />
                                    {$t(plier ? "settings.fold_all" : "settings.unfold_all")}
                                </button>
                            {/if}
                        </div>
                    {/if}
                </header>

                {@render children()}

                <div class="rg-aucun flex-col items-center gap-2 py-16 text-center">
                    <Icon icon="material-symbols:search-off-rounded" width="32" class="text-(--rg-mu2)" />
                    <p class="text-[15px] font-semibold text-(--rg-tx)">
                        {$t("settings.search_empty").replace("{query}", $rechercheReglages.trim())}
                    </p>
                    <p class="text-[13px] text-(--rg-mu)">{$t("settings.search_empty_hint")}</p>
                    <button
                        type="button"
                        class="mt-2 h-9 px-4 rounded-[10px] cursor-pointer text-[13px] font-semibold transition-colors
                               bg-(--rg-champ) border border-(--rg-bd) hover:border-(--rg-bd2) text-(--rg-tx)"
                        onclick={() => rechercheReglages.set("")}
                    >
                        {$t("settings.search_clear")}
                    </button>
                </div>
            </div>
        {/key}
    </div>
</div>
