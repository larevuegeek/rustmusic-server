<script lang="ts">
    import Icon from "@iconify/svelte";

    // Message sous un formulaire : erreur générale ou confirmation.
    let {
        error = null,
        success = null,
    }: {
        error?: string | null,
        success?: string | null,
    } = $props();
</script>

{#if error}
    <p class="mt-4 flex items-start gap-1.5 text-xs text-red-500" role="alert">
        <Icon icon="heroicons:exclamation-circle" class="w-3.5 h-3.5 shrink-0 mt-px" />
        {error}
    </p>
{:else if success}
    <p class="mt-4 flex items-center gap-1.5 text-xs text-emerald-600 dark:text-emerald-400">
        <Icon icon="lucide:check-circle" class="w-3.5 h-3.5 shrink-0" />
        {success}
    </p>
{/if}
