<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";

    // Le code d'installation, affiché dans la console du serveur : un boîtier sombre
    // de la hauteur du bouton, le code en chasse fixe, un bouton pour le coller.
    let {
        value = $bindable(""),
        error = undefined,
        onsubmit,
    }: { value?: string; error?: string; onsubmit: () => void } = $props();

    let input: HTMLInputElement;

    async function paste() {
        try {
            value = (await navigator.clipboard.readText()).trim();
        } catch {
            // Presse-papiers refusé : on laisse la main au clavier (Ctrl+V)
        }
        input?.focus();
    }

    function clear() {
        value = "";
        input?.focus();
    }
</script>

<div class="flex flex-col gap-2 w-full max-w-115">
    <label for="install_token" class="text-xs font-medium text-neutral-600 dark:text-[#D5DBD7]">
        {$t("ui.code_d_installation")}
    </label>

    <div
        class="flex items-center gap-3 h-14 pl-2 pr-2 rounded-2xl border transition-[border-color,box-shadow] duration-200
               bg-neutral-50 dark:bg-[#060707]
               {error
                 ? 'border-red-500/50 shadow-[0_0_0_4px_rgb(239_68_68/0.08)]'
                 : 'border-neutral-200 dark:border-white/10 focus-within:border-green-500/50 focus-within:shadow-[0_0_0_4px_rgb(0_201_80/0.1)]'}"
    >
        <span aria-hidden="true" class="size-10 shrink-0 rounded-xl flex items-center justify-center bg-green-500/10 text-green-600 dark:text-green-400">
            <Icon icon="lucide:key-round" width={17} />
        </span>

        <input
            bind:this={input}
            bind:value
            id="install_token"
            name="install_token"
            autocomplete="off"
            spellcheck="false"
            aria-invalid={error ? "true" : undefined}
            aria-describedby="install_token_help"
            placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
            onkeydown={(event) => event.key === "Enter" && onsubmit()}
            class="flex-1 min-w-0 h-full p-0 border-0 bg-transparent focus:ring-0 font-mono text-[13px] tracking-wide
                   text-neutral-800 dark:text-neutral-100 placeholder:text-neutral-400 dark:placeholder:text-white/20
                   autofill:[-webkit-text-fill-color:var(--color-neutral-800)] dark:autofill:[-webkit-text-fill-color:var(--color-neutral-100)]
                   autofill:shadow-[inset_0_0_0_100px_var(--color-neutral-50)] dark:autofill:shadow-[inset_0_0_0_100px_#060707]"
        />

        {#if value}
            <button
                type="button"
                onclick={clear}
                aria-label={$t("common.clear")}
                class="size-9 shrink-0 rounded-lg flex items-center justify-center cursor-pointer transition-colors
                       text-neutral-400 hover:text-neutral-700 hover:bg-neutral-200/60 dark:text-white/35 dark:hover:text-white/80 dark:hover:bg-white/6"
            >
                <Icon icon="lucide:x" width={15} />
            </button>
        {:else}
            <button
                type="button"
                onclick={paste}
                class="h-9 shrink-0 px-3 rounded-lg flex items-center gap-1.5 cursor-pointer transition-colors text-xs font-medium
                       text-neutral-600 bg-neutral-200/60 hover:bg-neutral-200 dark:text-[#D5DBD7] dark:bg-white/6 dark:hover:bg-white/10"
            >
                <Icon icon="lucide:clipboard-paste" width={14} />
                {$t("server.install_paste")}
            </button>
        {/if}
    </div>

    <p id="install_token_help" class="flex items-center gap-1.5 text-xs {error ? 'text-red-500 dark:text-red-400' : 'text-neutral-500 dark:text-[#8F9893]'}">
        <Icon icon={error ? "lucide:circle-alert" : "lucide:terminal"} width={13} class="shrink-0" />
        {error ?? $t("msg.affiche_dans_la_console_du_serveur_a_son")}
    </p>
</div>
