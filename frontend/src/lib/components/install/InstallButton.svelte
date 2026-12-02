<script lang="ts">
    import Icon from "@iconify/svelte";

    // Boutons de l'assistant. primary : pilule verte, l'icône dans une pastille sombre ;
    // back : pilule discrète, l'icône à gauche ; ghost : texte seul.
    let {
        label,
        variant = "primary",
        icon = variant === "primary" ? "lucide:arrow-right" : "lucide:arrow-left",
        type = "button",
        loading = false,
        disabled = false,
        emphasis = false,
        onclick = undefined,
    }: {
        label: string;
        variant?: "primary" | "back" | "ghost";
        icon?: string;
        type?: "button" | "submit";
        loading?: boolean;
        disabled?: boolean;
        // Action finale : un anneau vert autour du bouton
        emphasis?: boolean;
        onclick?: () => void;
    } = $props();
</script>

{#if variant === "primary"}
    <button
        {type}
        {onclick}
        disabled={disabled || loading}
        class="flex items-center gap-3.5 h-14 pl-7 pr-2.25 rounded-full cursor-pointer shrink-0
               bg-green-500 text-[#04140A] text-[15px] font-bold
               {emphasis
                 ? 'shadow-[0_16px_40px_rgb(0_201_80/0.45),0_0_0_6px_rgb(0_201_80/0.15),inset_0_1px_0_rgba(255,255,255,0.45)]'
                 : 'shadow-[0_16px_40px_rgb(0_201_80/0.45),inset_0_1px_0_rgba(255,255,255,0.45)]'}
               hover:brightness-110 {loading ? 'disabled:opacity-80 disabled:cursor-wait' : 'disabled:opacity-45 disabled:cursor-not-allowed disabled:shadow-none disabled:hover:brightness-100'} transition"
    >
        {label}
        <span aria-hidden="true" class="size-9.5 rounded-full flex items-center justify-center bg-[#04140A] text-green-400">
            <Icon
                icon={loading ? "lucide:loader-circle" : icon}
                width={16}
                class={loading ? "animate-spin" : icon === "lucide:play" ? "fill-current" : ""}
            />
        </span>
    </button>
{:else if variant === "ghost"}
    <button
        {type}
        {onclick}
        {disabled}
        class="h-12 px-4.5 rounded-full cursor-pointer shrink-0 text-sm font-semibold transition-colors
               text-neutral-600 hover:text-neutral-900 hover:bg-neutral-100
               dark:text-[#C3CBC6] dark:hover:text-white dark:hover:bg-white/4
               disabled:opacity-50 disabled:cursor-not-allowed"
    >
        {label}
    </button>
{:else}
    <button
        {type}
        {onclick}
        {disabled}
        class="flex items-center gap-2.5 h-12 pl-4 pr-5 rounded-full cursor-pointer shrink-0 text-sm font-semibold transition-colors
               border border-neutral-200 bg-neutral-50 text-neutral-700 hover:bg-neutral-100
               dark:border-white/12 dark:bg-white/3 dark:text-[#D5DBD7] dark:hover:bg-white/6
               disabled:opacity-50 disabled:cursor-not-allowed"
    >
        <Icon {icon} width={16} />
        {label}
    </button>
{/if}
