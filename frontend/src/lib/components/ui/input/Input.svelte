<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import type { HTMLInputAttributes } from "svelte/elements";

    let {
        label = null,
        name,
        placeholder = null,
        type = "text",
        value = $bindable(""),
        error = null,
        hint = null,
        icon = null,
        required = false,
        disabled = false,
        clearable = false,
        class: className = "",
        ...rest
    }: {
        label?: string | null,
        name: string,
        placeholder?: string | null,
        type?: HTMLInputAttributes["type"],
        value?: string,
        error?: string | null,
        hint?: string | null,
        icon?: string | null,
        required?: boolean,
        disabled?: boolean,
        clearable?: boolean,
        class?: string,
    } & HTMLInputAttributes = $props();


    // ─── Show/hide du mot de passe ───
    // L'œil apparaît automatiquement sur les champs type="password".
    let showPassword = $state(false);

    const isPassword = $derived(type === "password");
    const inputType = $derived(isPassword && showPassword ? "text" : type);

    // ─── Boutons à droite du champ ───
    const showClear = $derived(clearable && value.length > 0 && !disabled);
    const buttonCount = $derived((isPassword ? 1 : 0) + (showClear ? 1 : 0));

    function clear() {
        value = "";
    }
</script>


<div class="flex flex-col gap-1.5 {className}">

    {#if label}
        <label
            for={name}
            class="text-[11px] font-semibold uppercase tracking-wider
                   text-neutral-500 dark:text-neutral-400"
        >
            {label}

            {#if required}
                <span class="text-red-500">*</span>
            {/if}
        </label>
    {/if}


    <div class="relative">

        {#if icon}
            <span
                class="absolute left-4 top-1/2 -translate-y-1/2
                       pointer-events-none
                       text-neutral-400 dark:text-neutral-500"
            >
                <Icon {icon} width={16} />
            </span>
        {/if}

        <input
            id={name}
            {name}
            type={inputType}
            {placeholder}
            {required}
            {disabled}
            bind:value
            class="w-full rounded-xl border px-4 py-3 text-sm
                   bg-neutral-50 dark:bg-neutral-800/80
                   text-neutral-900 dark:text-neutral-100
                   placeholder-neutral-400 dark:placeholder-neutral-500
                   transition-all duration-200
                   focus:outline-none focus:ring-2 focus:border-transparent

                   disabled:opacity-50
                   disabled:cursor-not-allowed

                   {icon ? 'pl-11' : ''}
                   {buttonCount === 1 ? 'pr-11' : ''}
                   {buttonCount === 2 ? 'pr-18' : ''}

                   {error
                   ? 'border-red-400/60 focus:ring-red-500/40'
                   : 'border-neutral-200 dark:border-neutral-700 focus:ring-emerald-500/40 hover:border-neutral-300 dark:hover:border-neutral-600'}"
            {...rest}
        />


        {#if buttonCount > 0}
            <div
                class="absolute right-3 top-1/2 -translate-y-1/2
                       flex items-center gap-1"
            >

                <!-- Effacer le champ -->
                {#if showClear}
                    <button
                        type="button"
                        tabindex="-1"
                        aria-label={$t("ui.effacer_le_champ")}
                        onclick={clear}
                        class="w-6 h-6 rounded-full
                               flex items-center justify-center
                               cursor-pointer

                               text-neutral-400 dark:text-neutral-500
                               hover:text-neutral-600 dark:hover:text-neutral-300
                               hover:bg-neutral-200/60 dark:hover:bg-white/10

                               transition-colors duration-150"
                    >
                        <Icon icon="lucide:x" width={14} />
                    </button>
                {/if}


                <!-- Afficher/masquer le mot de passe -->
                {#if isPassword}
                    <button
                        type="button"
                        aria-label={showPassword ? $t("msg.masquer_le_mot_de_passe") : $t("msg.afficher_le_mot_de_passe")}
                        onclick={() => (showPassword = !showPassword)}
                        class="w-6 h-6 rounded-full
                               flex items-center justify-center
                               cursor-pointer

                               text-neutral-400 dark:text-neutral-500
                               hover:text-neutral-600 dark:hover:text-neutral-300
                               hover:bg-neutral-200/60 dark:hover:bg-white/10

                               transition-colors duration-150"
                    >
                        <Icon icon={showPassword ? "lucide:eye-off" : "lucide:eye"} width={14} />
                    </button>
                {/if}

            </div>
        {/if}

    </div>


    {#if error}
        <p class="flex items-center gap-1.5 text-xs text-red-500">
            <Icon icon="heroicons:exclamation-circle" class="w-3.5 h-3.5 shrink-0" />
            {error}
        </p>
    {:else if hint}
        <p class="text-[11px] text-neutral-400 dark:text-neutral-500">
            {hint}
        </p>
    {/if}

</div>
