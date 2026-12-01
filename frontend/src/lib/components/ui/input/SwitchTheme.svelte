<script lang="ts">
    // Interrupteur clair / sombre de la barre du haut (repris de la 0.4). Il reflète le thème
    // réellement affiché (y compris « Système ») ; le système et le contraste élevé se
    // choisissent dans le menu du profil.
    import Icon from "@iconify/svelte";

    import { t } from "$lib/i18n/i18n";
    import { theme } from "$lib/stores/ui/theme.store";

    let isDarkTheme = $state(typeof document !== "undefined" && document.documentElement.classList.contains("dark"));

    $effect(() => {
        const root = document.documentElement;
        const obs = new MutationObserver(() => (isDarkTheme = root.classList.contains("dark")));
        obs.observe(root, { attributes: true, attributeFilter: ["class"] });
        return () => obs.disconnect();
    });
</script>

<button
    type="button"
    role="switch"
    aria-checked={isDarkTheme}
    aria-label={isDarkTheme ? $t("settings.theme_light") : $t("settings.theme_dark")}
    title={isDarkTheme ? $t("settings.theme_light") : $t("settings.theme_dark")}
    onclick={() => theme.set(isDarkTheme ? "light" : "dark")}
    class="inline-flex items-center rounded-full p-1 cursor-pointer transition-colors bg-neutral-200 dark:bg-neutral-800"
>
    <span class="relative inline-flex h-7 w-12 items-center rounded-full transition-colors bg-neutral-300 dark:bg-neutral-700">
        <span class="absolute inline-flex h-6 w-6 items-center justify-center rounded-full bg-white shadow transition-transform {isDarkTheme ? 'translate-x-6' : 'translate-x-1'}">
            {#if isDarkTheme}
                <Icon icon="tabler:moon" width="16" class="text-neutral-800" />
            {:else}
                <Icon icon="tabler:sun" width="16" class="text-amber-500" />
            {/if}
        </span>
    </span>
</button>
