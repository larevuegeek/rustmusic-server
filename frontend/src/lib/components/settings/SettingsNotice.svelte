<script lang="ts">
  // Message sous un formulaire des réglages : erreur en rouge, réussite en vert d'accent.
  import Icon from "@iconify/svelte";

  let { error = null, success = null }: { error?: string | null; success?: string | null } = $props();
</script>

{#if error}
  <p class="flex items-start gap-1.5 text-[13px] text-red-600 dark:text-red-400" role="alert">
    <Icon icon="material-symbols:error-outline-rounded" width="16" class="shrink-0 mt-px" />{error}
  </p>
{:else if success}
  <p class="flex items-start gap-1.5 text-[13px] text-(--rg-gtx)" role="status">
    <Icon icon="material-symbols:check-circle-outline-rounded" width="16" class="shrink-0 mt-px" />{success}
  </p>
{/if}
