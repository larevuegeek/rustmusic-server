<script lang="ts">
  // Le compositeur de playlist intelligente posé dans une page (lien direct) plutôt qu'en popin :
  // même carte que la popin, centrée, avec son titre.
  import Icon from "@iconify/svelte";
  import SmartPlaylistPopin from "./SmartPlaylistPopin.svelte";

  let { title, playlistId = null, mix = false, onclose }: { title: string; playlistId?: number | null; mix?: boolean; onclose: (created: number | null) => void } = $props();
</script>

<div class="biblio-maquette h-full overflow-y-auto scrollbar-app px-4 md:px-8 py-8">
  <div class="mx-auto max-w-3xl flex flex-col rounded-2xl overflow-hidden border border-(--rg-bd) bg-(--rg-carte) shadow-[0_24px_60px_rgba(0,0,0,0.12)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.5)]">
    <h1 class="shrink-0 flex items-center gap-2.5 px-7 pt-5 pb-3 border-b border-(--rg-bd) text-base font-semibold text-(--rg-tx)">
      <span class="w-7 h-7 rounded-lg flex items-center justify-center bg-(--rg-gbg) text-(--rg-gtx)"><Icon icon="lucide:sparkles" width="15" /></span>
      {title}
    </h1>
    <SmartPlaylistPopin {playlistId} {mix} {onclose} />
  </div>
</div>
