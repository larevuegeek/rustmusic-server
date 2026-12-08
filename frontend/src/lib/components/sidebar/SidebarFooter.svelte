<script lang="ts">
    import ProfilIcon from "$lib/components/profil/ProfilIcon.svelte";
    // Pied de la barre latérale (repris de la 0.4) : le profil qui écoute, avatar en relief
    // sur un halo de sa couleur, et l'état de la bibliothèque (dernier scan, dossiers,
    // rescan). Une languette le réduit à une ligne.
    import Icon from "@iconify/svelte";
    import { settingsStore } from "$lib/stores/settings/settings.store";
    import { isButtonShown, type ButtonKey } from "$lib/config/shownButtons";
    import { goto } from "$app/navigation";
    import { slide } from "svelte/transition";

    import { lang, t } from "$lib/i18n/i18n";
    import { parseServerDate } from "$lib/utils/date";
    import { sendJson } from "$lib/api/json";
    import { sendOrToast } from "$lib/api/notify";
    import { profilPopinStore } from "$lib/stores/profil/profilPopin.store";
    import { libraryStore } from "$lib/stores/library/library.store";
    import { shellSettings } from "$lib/stores/ui/shellSettings.store";
    import { sidebarOpen } from "$lib/stores/ui/sidebar.store";
    import type { ProfilData } from "$lib/types/response/account";
    import type { Library } from "$lib/types/response/library";
    import { motion } from "$lib/utils/motion";

    let { library, profil, replie = false }: { library: Library | null; profil: ProfilData | null; replie?: boolean } = $props();

    const couleur = $derived(profil?.color ?? "#22c55e");
    const avatar = $derived(profil?.avatar ? `/api/account/profils/${profil.id}/avatar?v=${encodeURIComponent(profil.avatar)}` : null);

    let rescanEnCours = $state(false);
    let dernierScan = $state<string | null>(null);
    let maintenant = $state(Date.now());

    // La tâche de cette bibliothèque (import ou rescan), d'après le suivi du serveur
    const tache = $derived.by(() => {
        const tasks = $libraryStore.tasks;
        if (!tasks?.running || !library) return null;
        const p = tasks["rescan-progress"] ?? tasks["import-progress"];
        if (p && p.library_id !== library.id) return null;
        return p ? { current: p.current, total: p.total } : { current: 0, total: 0 };
    });
    const enScan = $derived(rescanEnCours || !!tache);
    const pourcent = $derived(tache && tache.total > 0 ? Math.min(100, (tache.current * 100) / tache.total) : null);
    const compte = $derived(tache && tache.total > 0 ? `${tache.current.toLocaleString($lang)} / ${tache.total.toLocaleString($lang)}` : "");

    /** « à l'instant », « il y a 3 min », « il y a 2 h », « il y a 5 j ». */
    function shortSince(date: string, now: number): string {
        const at = parseServerDate(date)?.getTime() ?? Number.NaN;
        const min = Math.max(0, Math.round((now - at) / 60000));
        if (Number.isNaN(min) || min < 1) return $t("sidebar.just_now");
        if (min < 60) return $t("sidebar.ago_min").replace("{n}", String(min));
        if (min < 1440) return $t("sidebar.ago_h").replace("{n}", String(Math.round(min / 60)));
        return $t("sidebar.ago_d").replace("{n}", String(Math.round(min / 1440)));
    }

    const statut = $derived.by(() => {
        if (enScan) {
            if (pourcent === null) return $t("sidebar.scanning");
            const p = new Intl.NumberFormat($lang, { style: "percent" }).format(Math.floor(pourcent) / 100);
            return `${$t("sidebar.scanning")} ${p}`;
        }
        return dernierScan ? $t("sidebar.scanned").replace("{ago}", shortSince(dernierScan, maintenant)) : $t("sidebar.never_scanned");
    });

    // Relu à chaque fin de scan ; l'horloge rafraîchit « il y a 3 min ».
    $effect(() => {
        const id = library?.id;
        if (id == null || enScan) return;
        sendJson<string | null>(`/api/libraries/${id}/last-scan`).then(({ result }) => {
            if (library?.id === id) dernierScan = result?.data ?? null;
        });
    });
    $effect(() => {
        const minuterie = setInterval(() => (maintenant = Date.now()), 30_000);
        return () => clearInterval(minuterie);
    });

    async function rescanLibrary() {
        const id = library?.id;
        if (id == null || enScan) return;
        rescanEnCours = true;
        await sendOrToast(`/api/libraries/${id}/scan`, "POST");
        libraryStore.refresh();
        rescanEnCours = false;
    }

    function openFolders() {
        if (!library) return;
        goto(`/library/${library.id}/manage`);
        sidebarOpen.set(false);
    }

    // « Qui écoute ? » plein écran, comme la 0.4
    function openProfile() {
        profilPopinStore.open();
    }

    // Texte sombre sur une couleur claire, blanc sinon.
    const texteAvatar = $derived.by(() => {
        const m = /^#?([0-9a-f]{6})$/i.exec(couleur);
        if (!m) return "#fff";
        const n = parseInt(m[1], 16);
        const lum = (0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) / 255;
        return lum > 0.55 ? "#04140a" : "#fff";
    });

    const reduit = $derived($shellSettings.sidebar_footer_collapsed);
    // Boutons masqués dans Apparence › Boutons affichés (#61)
    const voir = $derived((cle: ButtonKey) => isButtonShown($settingsStore, cle));
    const toggleCollapsed = () => shellSettings.toggle("sidebar_footer_collapsed");

    const titreProfil = $derived(`${profil?.name ?? ""} — ${$t("sidebar.profile_active")}`);
    const titreRescan = $derived(enScan ? `${statut} ${compte}`.trim() : `${$t("sidebar.rescan_title")} — ${statut}`);
</script>

{#snippet avatarRond(taille: string)}
    <span class="sb-avatar {taille} rounded-full shrink-0 overflow-hidden flex items-center justify-center font-extrabold" style="--profil: {couleur}; color: {texteAvatar};">
        {#if avatar}
            <img src={avatar} alt="" class="w-full h-full object-cover" draggable="false" />
        {:else if profil?.icon}
            <ProfilIcon id={profil.icon} class="w-[58%] h-[58%]" trait={2} />
        {:else}
            {profil?.name?.charAt(0)?.toUpperCase() ?? "?"}
        {/if}
    </span>
{/snippet}

<!-- `grand` : bouton de la colonne repliée ; sinon, bouton de la pilule. -->
{#snippet bouton(icone: string, label: string, action: () => void, grand: boolean, desactive = false, classeIcone = "")}
    <button
        type="button"
        class="relative shrink-0 flex items-center justify-center cursor-pointer transition-colors
               text-(--sb-mu) enabled:hover:bg-(--sb-s2) enabled:hover:text-(--sb-tx) disabled:cursor-default
               {grand ? 'w-12 h-12 rounded-lg' : 'w-7 h-7 rounded-md text-(--sb-tx2)'}"
        onclick={action}
        disabled={desactive}
        title={label}
        aria-label={label}
    >
        <Icon icon={icone} width={grand ? 22 : 17} class={classeIcone} />
    </button>
{/snippet}

{#snippet dossiers(grand: boolean)}
    {@render bouton("material-symbols:folder-open-outline-rounded", $t("sidebar.library_folders"), openFolders, grand)}
{/snippet}

{#snippet rescan(grand: boolean)}
    {@render bouton("material-symbols:refresh-rounded", titreRescan, rescanLibrary, grand, enScan, enScan ? "animate-spin motion-reduce:animate-none text-amber-400" : "")}
{/snippet}

{#if replie}
    <div class="shrink-0 w-full flex flex-col items-center gap-1 pt-2.5 border-t border-(--sb-sep)">
        {#if library}
            {#if voir("collapsed_folders")}{@render dossiers(true)}{/if}
            <!-- La pastille ne s'allume que pendant un scan : au repos, elle ne disait rien (#61). -->
            {#if voir("collapsed_rescan")}
            <span class="relative">
                {@render rescan(true)}
                {#if enScan}
                    <span class="absolute top-2.5 right-2.5 w-2 h-2 rounded-full ring-2 ring-(--sb-bg) pointer-events-none
                                 bg-amber-400 animate-pulse motion-reduce:animate-none"></span>
                {/if}
            </span>
            {/if}
        {/if}
        {#if voir("collapsed_profile")}
        <button type="button" class="mt-1 cursor-pointer rounded-full" onclick={openProfile} title={titreProfil}>
            {@render avatarRond("w-8.5 h-8.5 text-sm")}
        </button>
        {/if}
    </div>
{:else}
    <!-- Languette : un onglet posé sur le bord de la carte, qui la réduit à une ligne.
         Elle chevauche le bas de la liste ; autour d'elle, la liste reste visible et cliquable. -->
    <div class="shrink-0 -mt-7 relative z-10 flex flex-col items-center pointer-events-none">
        <button
            type="button"
            class="pointer-events-auto relative z-10 -mb-px w-10 h-4 flex items-center justify-center rounded-t-lg cursor-pointer
                   bg-(--sb-pied) border border-b-0 border-(--sb-piedbd) text-(--sb-mu) hover:text-(--sb-tx) transition-colors"
            onclick={toggleCollapsed}
            title={reduit ? $t("sidebar.footer_expand") : $t("sidebar.footer_collapse")}
            aria-label={reduit ? $t("sidebar.footer_expand") : $t("sidebar.footer_collapse")}
            aria-expanded={!reduit}
        >
            <Icon icon={reduit ? "material-symbols:keyboard-arrow-up-rounded" : "material-symbols:keyboard-arrow-down-rounded"} width="16" />
        </button>

        <div class="sb-pied-carte pointer-events-auto relative overflow-hidden w-full flex flex-col rounded-[14px] border border-(--sb-piedbd)" style="--profil: {couleur};">
            {#if reduit}
                <!-- Réduit : une ligne, qui se redéplie au clic. -->
                <button
                    type="button"
                    class="flex items-center gap-2 py-1.5 pl-2 pr-2.5 min-w-0 text-left cursor-pointer"
                    onclick={toggleCollapsed}
                    title={$t("sidebar.footer_expand")}
                    transition:slide={{ duration: motion(180) }}
                >
                    {@render avatarRond("w-6 h-6 text-[11px]")}
                    <b class="text-[13px] font-bold truncate text-(--sb-tx) shrink-0 max-w-[40%]">{profil?.name ?? "—"}</b>
                    {#if library}
                        <span class="sb-point w-1.5 h-1.5 rounded-full shrink-0 {enScan ? 'text-amber-400 animate-pulse motion-reduce:animate-none' : 'text-(--sb-point)'}"></span>
                        <small class="min-w-0 text-xs truncate tabular-nums text-(--sb-mu)">{statut}</small>
                    {/if}
                </button>
            {:else}
                <div transition:slide={{ duration: motion(180) }}>
                    <div class="flex items-center gap-2.5 pt-2 pb-1.5 pl-2 pr-1.5">
                        <button type="button" class="group flex items-center gap-2.5 min-w-0 flex-1 text-left cursor-pointer" onclick={openProfile} title={titreProfil}>
                            {@render avatarRond("w-8.5 h-8.5 text-sm")}
                            <span class="flex flex-col gap-px min-w-0">
                                <b class="text-sm font-bold truncate text-(--sb-tx) group-hover:underline underline-offset-2 decoration-(--sb-mu)">{profil?.name ?? "—"}</b>
                                <small class="text-xs truncate text-(--sb-mu)">{$t("sidebar.profile_active")}</small>
                            </span>
                        </button>
                        {#if voir("expanded_settings")}
                            {@render bouton("material-symbols:settings-outline-rounded", $t("sidebar.settings"), () => { goto("/account/settings/general"); sidebarOpen.set(false); }, false)}
                        {/if}
                    </div>

                    {#if library}
                        <div class="flex items-center gap-2.5 py-1 pl-2 pr-1.5 border-t border-(--sb-piedbd)">
                            <span class="w-8.5 shrink-0 flex justify-center">
                                <span class="sb-point w-1.5 h-1.5 rounded-full {enScan ? 'text-amber-400 animate-pulse motion-reduce:animate-none' : 'text-(--sb-point)'}"></span>
                            </span>
                            <small class="flex-1 min-w-0 text-xs truncate tabular-nums text-(--sb-mu)" title={library.name}>{statut}</small>
                            <span class="flex items-center gap-0.5 shrink-0">
                                {#if voir("expanded_folders")}{@render dossiers(false)}{/if}
                                {#if voir("expanded_rescan")}{@render rescan(false)}{/if}
                            </span>
                        </div>
                    {/if}
                </div>
            {/if}

            {#if enScan && pourcent !== null}
                <span class="absolute left-0 bottom-0 h-0.5 bg-amber-400 transition-[width] duration-300" style="width: {pourcent}%;"></span>
            {/if}
        </div>
    </div>
{/if}
