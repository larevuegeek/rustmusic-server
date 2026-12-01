<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import type { Snippet } from "svelte";

    // Champ de l'assistant, dans le style du code d'installation : boîtier sombre,
    // icône dans un carré vert, anneau vert au focus (rouge en erreur), aide dessous.
    // `children` s'insère entre le champ et l'aide (jauge du mot de passe…).
    let {
        label,
        name,
        value = $bindable(""),
        type = "text",
        icon,
        placeholder = "",
        hint = undefined,
        error = undefined,
        autocomplete = undefined,
        required = false,
        children,
    }: {
        label: string;
        name: string;
        value?: string;
        type?: "text" | "email" | "password";
        icon: string;
        placeholder?: string;
        hint?: string;
        error?: string;
        autocomplete?: HTMLInputElement["autocomplete"];
        required?: boolean;
        children?: Snippet;
    } = $props();

    let reveal = $state(false);
    const isPassword = $derived(type === "password");
    const inputType = $derived(isPassword && reveal ? "text" : type);
</script>

<div class="flex flex-col gap-2 short:gap-1.5 min-w-0">
    <label for={name} class="text-xs font-medium text-neutral-600 dark:text-[#D5DBD7]">
        {label}
        {#if required}<span aria-hidden="true" class="text-green-500">*</span>{/if}
    </label>

    <div
        class="flex items-center gap-3 h-13 pl-1.5 pr-1.5 rounded-2xl border transition-[border-color,box-shadow] duration-200
               bg-neutral-50 dark:bg-[#060707]
               {error
                 ? 'border-red-500/50 shadow-[0_0_0_4px_rgb(239_68_68/0.08)]'
                 : 'border-neutral-200 dark:border-white/10 focus-within:border-green-500/50 focus-within:shadow-[0_0_0_4px_rgb(0_201_80/0.1)]'}"
    >
        <span aria-hidden="true" class="size-10 shrink-0 rounded-xl flex items-center justify-center bg-green-500/10 text-green-600 dark:text-green-400">
            <Icon {icon} width={17} />
        </span>

        <input
            id={name}
            {name}
            type={inputType}
            bind:value
            {placeholder}
            {autocomplete}
            {required}
            aria-invalid={error ? "true" : undefined}
            aria-describedby={error || hint ? `${name}_help` : undefined}
            class="flex-1 min-w-0 h-full p-0 border-0 bg-transparent focus:ring-0 text-[15px] font-medium
                   text-neutral-800 dark:text-neutral-100 placeholder:font-normal placeholder:text-neutral-400 dark:placeholder:text-white/25
                   autofill:[-webkit-text-fill-color:var(--color-neutral-800)] dark:autofill:[-webkit-text-fill-color:var(--color-neutral-100)]
                   autofill:shadow-[inset_0_0_0_100px_var(--color-neutral-50)] dark:autofill:shadow-[inset_0_0_0_100px_#060707]"
        />

        {#if isPassword}
            <button
                type="button"
                onclick={() => (reveal = !reveal)}
                aria-label={reveal ? $t("msg.masquer_le_mot_de_passe") : $t("msg.afficher_le_mot_de_passe")}
                class="size-10 shrink-0 rounded-xl flex items-center justify-center cursor-pointer transition-colors
                       text-neutral-400 hover:text-neutral-700 hover:bg-neutral-200/60 dark:text-white/35 dark:hover:text-white/80 dark:hover:bg-white/6"
            >
                <Icon icon={reveal ? "lucide:eye-off" : "lucide:eye"} width={16} />
            </button>
        {/if}
    </div>

    {@render children?.()}

    {#if error || hint}
        <p id="{name}_help" class="flex items-start gap-1.5 text-xs leading-snug {error ? 'text-red-500 dark:text-red-400' : 'text-neutral-500 dark:text-[#97A09B] short:hidden'}">
            {#if error}<Icon icon="lucide:circle-alert" width={13} class="shrink-0 mt-px" />{/if}
            {error ?? hint}
        </p>
    {/if}
</div>
