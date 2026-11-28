<script lang="ts">
    import Icon from "@iconify/svelte";
    import type { Snippet } from "svelte";
    import type { HTMLButtonAttributes } from "svelte/elements";

    type Variant = "primary" | "soft" | "ghost" | "danger" | "danger-ghost";
    type Size = "sm" | "md" | "lg";

    let {
        label = null,
        icon = null,
        iconRight = null,
        variant = "primary",
        size = "md",
        type = "button",
        disabled = false,
        loading = false,
        block = false,
        onclick = null,
        children = null,
        class: className = "",
        ...rest
    }: {
        label?: string | null,
        icon?: string | null,
        iconRight?: string | null,
        variant?: Variant,
        size?: Size,
        type?: "button" | "submit" | "reset",
        disabled?: boolean,
        loading?: boolean,
        block?: boolean,
        onclick?: ((event: MouseEvent) => void) | null,
        children?: Snippet | null,
        class?: string,
    } & Omit<HTMLButtonAttributes, "children"> = $props();


    // ─── Styles par variante ───
    const variants: Record<Variant, string> = {
        primary: `text-white
                  bg-linear-to-br from-emerald-500 to-emerald-600
                  shadow-lg shadow-emerald-500/20
                  hover:brightness-110 hover:shadow-xl`,

        soft:    `text-emerald-600/80 dark:text-emerald-400/70
                  hover:text-emerald-600 dark:hover:text-emerald-400
                  hover:bg-emerald-500/10`,

        ghost:   `text-neutral-500 dark:text-neutral-400
                  hover:text-neutral-700 dark:hover:text-neutral-300
                  hover:bg-neutral-100 dark:hover:bg-white/8`,

        danger:  `text-white
                  bg-linear-to-br from-red-500 to-red-600
                  shadow-lg shadow-red-500/20
                  hover:brightness-110 hover:shadow-xl`,

        // Action destructrice discrète : neutre au repos, rouge au survol
        // (croix de retrait dans une liste, suppression d'un favori…)
        "danger-ghost": `text-neutral-400 dark:text-neutral-500
                         hover:text-red-500 dark:hover:text-red-400
                         hover:bg-red-500/10`,
    };

    // ─── Dimensions par taille ───
    const sizes: Record<Size, { btn: string; icon: number }> = {
        sm: { btn: "px-3 py-1.5 text-[11px] font-medium gap-1.5", icon: 12 },
        md: { btn: "px-5 py-2 text-sm font-semibold gap-2",       icon: 14 },
        lg: { btn: "px-7 py-2.5 text-sm font-semibold gap-2",     icon: 15 },
    };
</script>


<button
    {...rest}
    {type}
    disabled={disabled || loading}
    class="inline-flex items-center justify-center
           rounded-full
           cursor-pointer
           active:scale-[0.97]
           transition-all duration-150

           disabled:opacity-50
           disabled:pointer-events-none

           {sizes[size].btn}
           {variants[variant]}
           {block ? 'w-full' : ''}
           {className}"
    {onclick}
>

    {#if loading}
        <Icon icon="lucide:loader-circle" width={sizes[size].icon} class="animate-spin" />
    {:else if icon}
        <Icon {icon} width={sizes[size].icon} />
    {/if}


    {#if children}
        {@render children()}
    {:else if label}
        {label}
    {/if}


    {#if iconRight && !loading}
        <Icon icon={iconRight} width={sizes[size].icon} />
    {/if}

</button>
