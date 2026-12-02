<script lang="ts">
    import ProfilIcon from "$lib/components/profil/ProfilIcon.svelte";
    // Pilule du profil de la barre du haut (repris de la 0.4) : avatar, nom, et son menu —
    // changer de profil, statistiques, réglages, raccourcis, thème, langue, déconnexion.
    import Icon from "@iconify/svelte";
    import { goto } from "$app/navigation";
    import { page } from "$app/state";
    import { scale } from "svelte/transition";

    import { LANGUAGES, lang, setLang, t } from "$lib/i18n/i18n";
    import { apiFetch } from "$lib/api/http";
    import ShortcutsHelp from "$lib/components/player/ShortcutsHelp.svelte";
    import { activeProfil } from "$lib/stores/profil/profil.store";
    import { profilPopinStore } from "$lib/stores/profil/profilPopin.store";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import { theme, THEMES, type Theme } from "$lib/stores/ui/theme.store";
    import type { MeData } from "$lib/types/response/account";
    import type { Library } from "$lib/types/response/library";
    import { motion } from "$lib/utils/motion";
    import { closeOnOutside } from "$lib/utils/portal";

    let isOpen = $state(false);
    let menuEl: HTMLElement | null = $state(null);
    let loggingOut = $state(false);

    const me = $derived(page.data.me as MeData | undefined);
    const profil = $derived(me?.profils.find((p) => p.id === $activeProfil) ?? me?.profils[0] ?? null);
    const profilColor = $derived(profil?.color ?? "#22c55e");
    const avatar = $derived(profil?.avatar ? `/api/account/profils/${profil.id}/avatar?v=${encodeURIComponent(profil.avatar)}` : null);

    // Les statistiques sont celles d'une bibliothèque : l'ouverte, sinon celle par défaut
    const statsLibrary = $derived.by(() => {
        const libraries = (page.data.libraries ?? []) as Library[];
        return libraries.find((l) => l.id === Number(page.params.id)) ?? libraries.find((l) => l.is_default) ?? libraries[0] ?? null;
    });

    const THEME_ICONS: Record<Theme, string> = { system: "lucide:sun-moon", light: "lucide:sun", dark: "lucide:moon", contrast: "lucide:contrast" };
    const THEME_LABELS: Record<Theme, string> = {
        system: "msg.theme_du_systeme",
        light: "msg.theme_clair",
        dark: "msg.theme_sombre",
        contrast: "msg.contraste_eleve",
    };

    $effect(() => {
        if (!isOpen) return;
        return closeOnOutside(() => [menuEl], () => (isOpen = false));
    });

    function go(path: string) {
        isOpen = false;
        goto(path);
    }

    // « Qui écoute ? » en plein écran (0.4) : choisir, créer, modifier ou supprimer un profil.
    function openProfileSwitch() {
        isOpen = false;
        profilPopinStore.open();
    }

    function openShortcuts() {
        isOpen = false;
        popinStore.open($t("server.shortcuts"), ShortcutsHelp, {}, { icon: "lucide:keyboard" });
    }

    async function logout() {
        loggingOut = true;
        try {
            // Le serveur révoque la session et efface le cookie ; même s'il ne répond pas,
            // on renvoie au login (la garde de l'application tranchera)
            await apiFetch("/api/auth/logout", { method: "POST" });
        } catch {
            // ignoré : la redirection suffit
        } finally {
            loggingOut = false;
            isOpen = false;
        }
        await goto("/auth/login", { invalidateAll: true });
    }

    const item = "w-full flex items-center gap-2.5 px-3 py-2 rounded-lg text-left cursor-pointer text-[13px] text-neutral-700 dark:text-neutral-300 hover:bg-neutral-100/80 dark:hover:bg-white/5 transition-colors duration-100";
    const itemIcon = "text-neutral-400 dark:text-neutral-500";
</script>

<div class="relative" bind:this={menuEl}>
    <button
        type="button"
        class="group flex items-center gap-2 rounded-full border py-1 pl-1 pr-2.5 transition backdrop-blur-md cursor-pointer
               bg-white border-(--c-bord) hover:border-(--c-bord2)
               dark:bg-neutral-900/60 dark:border-white/10 dark:hover:bg-neutral-900/75 dark:hover:border-white/20"
        aria-label={$t("profil.menu_aria")}
        aria-haspopup="menu"
        aria-expanded={isOpen}
        onclick={() => (isOpen = !isOpen)}
    >
        <span class="relative grid place-items-center w-7.5 h-7.5 rounded-full overflow-hidden text-[11px] font-bold text-white" style="background: {profilColor};">
            {#if avatar}
                <img src={avatar} alt={$t("profil.avatar_alt")} class="w-full h-full object-cover" draggable="false" />
            {:else if profil?.icon}
                <ProfilIcon id={profil.icon} class="w-[58%] h-[58%]" trait={2} />
            {:else}
                {profil?.name?.charAt(0)?.toUpperCase() ?? "?"}
            {/if}
        </span>
        <span class="hidden lg:block text-sm font-medium text-neutral-900 dark:text-neutral-100 max-w-24 truncate">
            {profil?.name ?? $t("profil.fallback_name")}
        </span>
        <svg class="w-3.5 h-3.5 text-neutral-400 transition-transform duration-200 {isOpen ? 'rotate-180' : ''}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
            <path d="m6 9 6 6 6-6" />
        </svg>
    </button>

    {#if isOpen}
        <div class="absolute top-full right-0 mt-2 z-50 w-64" transition:scale={{ duration: motion(120), start: 0.97 }}>
            <div role="menu" class="sb-menu rounded-xl border overflow-hidden bg-white/98 dark:bg-neutral-900/98 backdrop-blur-xl border-neutral-200/60 dark:border-white/8 shadow-xl shadow-black/10 dark:shadow-black/40">
                <!-- Le profil qui écoute, et le compte qui est connecté -->
                <div class="px-4 py-3 border-b border-neutral-200/60 dark:border-white/6">
                    <div class="flex items-center gap-2.5">
                        <div class="w-8 h-8 rounded-full shrink-0 overflow-hidden flex items-center justify-center text-[11px] font-bold text-white" style="background: {profilColor};">
                            {#if avatar}
                                <img src={avatar} alt="" class="w-full h-full object-cover" draggable="false" />
                            {:else if profil?.icon}
                                <ProfilIcon id={profil.icon} class="w-[58%] h-[58%]" trait={2} />
                            {:else}
                                {profil?.name?.charAt(0)?.toUpperCase() ?? "?"}
                            {/if}
                        </div>
                        <div class="min-w-0">
                            <p class="text-[13px] font-medium text-neutral-800 dark:text-neutral-200 truncate">{profil?.name ?? $t("profil.fallback_name")}</p>
                            <p class="text-[10px] text-neutral-500 dark:text-neutral-400 truncate">
                                {me?.user.role === "admin" ? $t("profil.admin") : $t("profil.user")}{#if me} · {me.user.display_name ?? me.user.username}{/if}
                            </p>
                        </div>
                    </div>
                </div>

                <div class="py-1 px-1">
                    <button type="button" role="menuitem" class={item} onclick={openProfileSwitch}>
                        <Icon icon="lucide:users" width="15" class={itemIcon} />{$t("menu.change_profil")}
                    </button>
                    {#if statsLibrary}
                        <button type="button" role="menuitem" class={item} onclick={() => go(`/stats?library=${statsLibrary.id}`)}>
                            <Icon icon="lucide:bar-chart-3" width="15" class={itemIcon} />{$t("stats.title")}
                        </button>
                    {/if}
                    <button type="button" role="menuitem" class={item} onclick={() => go("/account/settings/general")}>
                        <Icon icon="lucide:settings" width="15" class={itemIcon} />{$t("menu.settings")}
                    </button>
                    <button type="button" role="menuitem" class={item} onclick={openShortcuts}>
                        <Icon icon="lucide:keyboard" width="15" class={itemIcon} />{$t("server.shortcuts")}
                    </button>
                    <button type="button" role="menuitem" class={item} onclick={() => go("/feedback")}>
                        <Icon icon="lucide:message-circle" width="15" class={itemIcon} />{$t("menu.feedback")}
                    </button>
                </div>

                <!-- Thème : le système, clair, sombre ou contraste élevé -->
                <div class="px-2 pt-1 pb-2 border-t border-neutral-200/60 dark:border-white/6">
                    <p class="px-1 pt-1.5 pb-1.5 text-[10px] font-semibold uppercase tracking-widest text-neutral-500">{$t("server.theme")}</p>
                    <div class="grid grid-cols-4 gap-1" role="radiogroup" aria-label={$t("server.theme")}>
                        {#each THEMES as value (value)}
                            <button type="button" role="radio" aria-checked={$theme === value} title={$t(THEME_LABELS[value])} aria-label={$t(THEME_LABELS[value])}
                                    class="h-8 flex items-center justify-center rounded-lg cursor-pointer transition-colors
                                           {$theme === value ? 'bg-emerald-500/12 text-emerald-700 dark:text-emerald-400 ring-1 ring-emerald-500/30' : 'text-neutral-500 hover:bg-neutral-100 dark:hover:bg-white/5'}"
                                    onclick={() => theme.set(value)}>
                                <Icon icon={THEME_ICONS[value]} width="16" />
                            </button>
                        {/each}
                    </div>
                </div>

                <!-- Langue de l'interface -->
                <div class="px-2 pb-2 border-t border-neutral-200/60 dark:border-white/6" role="group" aria-label={$t("server.language")}>
                    <p class="px-1 pt-2.5 pb-1.5 text-[10px] font-semibold uppercase tracking-widest text-neutral-500">{$t("server.language")}</p>
                    <div class="flex flex-wrap gap-1">
                        {#each LANGUAGES as language (language.code)}
                            <button type="button" onclick={() => setLang(language.code)} title={language.name} aria-pressed={$lang === language.code}
                                    class="px-2 py-1 rounded-md text-[11px] font-semibold uppercase cursor-pointer transition-colors
                                           {$lang === language.code ? 'bg-emerald-500/12 text-emerald-700 dark:text-emerald-400' : 'text-neutral-500 hover:text-neutral-800 dark:hover:text-neutral-200 hover:bg-neutral-100 dark:hover:bg-white/5'}">{language.code}</button>
                        {/each}
                    </div>
                </div>

                <div class="h-px mx-3 bg-neutral-200/60 dark:bg-white/6"></div>

                <div class="py-1 px-1">
                    <button
                        type="button"
                        role="menuitem"
                        class="w-full flex items-center gap-2.5 px-3 py-2 rounded-lg text-left cursor-pointer text-[13px] text-red-600/80 dark:text-red-400/80
                               hover:bg-red-500/8 dark:hover:bg-red-500/10 hover:text-red-600 dark:hover:text-red-400 disabled:opacity-50 transition-colors duration-100"
                        onclick={logout}
                        disabled={loggingOut}
                    >
                        <Icon icon={loggingOut ? "lucide:loader-circle" : "lucide:log-out"} width="15" class={loggingOut ? "animate-spin" : ""} />
                        {$t("server.logout")}
                    </button>
                </div>
            </div>
        </div>
    {/if}
</div>
