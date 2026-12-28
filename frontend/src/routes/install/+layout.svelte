<script lang="ts">
    import { t } from "#lib/i18n/i18n.ts";
    import LogoRustMusic from "#lib/components/ui/logo/LogoRustMusic.svelte";
    import { APP_VERSION } from "#lib/config/whatsNew.ts";

    let { children } = $props();
</script>

<!-- La page ne défile pas : la carte s'adapte, et seul son contenu défile si l'écran est trop petit -->
<div class="relative flex-1 min-h-0 flex flex-col overflow-hidden font-display text-neutral-800 dark:text-[#F4F6F5]">

    <div
        aria-hidden="true"
        class="absolute inset-0 pointer-events-none"
        style="background: linear-gradient(160deg, #22c55e0a 0%, transparent 40%, #22c55e08 100%);"
    ></div>
    <div aria-hidden="true" class="decor-flou absolute -top-24 -left-24 w-96 h-96 rounded-full blur-[110px] opacity-15 pointer-events-none bg-emerald-500"></div>
    <div aria-hidden="true" class="decor-flou absolute -bottom-32 -right-24 w-md h-112 rounded-full blur-[130px] opacity-10 pointer-events-none bg-emerald-500"></div>

    <header class="relative flex items-center justify-between gap-4 px-6 md:px-10 py-5">
        <LogoRustMusic width={170} />

        <div class="flex items-center gap-2.25 h-8 px-3.5 rounded-full border border-green-500/30 bg-green-500/10 text-xs font-semibold text-green-600 dark:text-green-400">
            <span aria-hidden="true" class="install-led size-1.5 rounded-full bg-green-500 dark:bg-green-400 shadow-[0_0_8px_var(--color-green-400)]"></span>
            {$t("ui.installation_du_serveur")}
        </div>
    </header>

    {@render children()}

    <footer class="relative flex flex-wrap items-center justify-center gap-x-6 gap-y-1 pb-3 text-xs text-center text-neutral-500 dark:text-[#A3ACA7]">
        <span>RustMusic Server · v{APP_VERSION} · GPL-3.0</span>
        <a
            href="https://rustmusic.dev"
            target="_blank"
            rel="noopener"
            class="flex items-center min-h-11 text-neutral-600 dark:text-[#D8DEDA] hover:text-green-600 dark:hover:text-white transition-colors"
        >
            {$t("ui.besoin_d_aide")} {$t("ui.documentation_et_communaute")}
        </a>
    </footer>
</div>
