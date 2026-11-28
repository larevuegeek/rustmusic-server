<script lang="ts">

let {
    title = '',
    description = null,
} : {
    title: string,
    description: string | null
} = $props();

</script>

<div class="mb-8">
    <h2
        class="text-xl font-bold tracking-tight
            text-neutral-900 dark:text-neutral-100"
    >
        {title}
    </h2>

    <div
        class="mt-1.5 h-0.5 w-10 rounded-full
            bg-emerald-500"
    ></div>

    {#if description }
    <p
        class="mt-3 text-sm leading-relaxed
            text-neutral-500 dark:text-neutral-400"
    >
        {description}
    </p>
    {/if}
</div>