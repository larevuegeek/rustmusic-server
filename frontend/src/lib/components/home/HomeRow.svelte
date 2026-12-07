<script lang="ts">
  // Une ligne compacte d'un bloc étroit de l'accueil (RustMusic 0.5.3, HomeRow) :
  // pochette 48 px, titre, détail.
  import Icon from "@iconify/svelte";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";

  let { cover = null, title, detail = "", icon = "lucide:disc-album", onclick }: {
    cover?: string | null;
    title: string;
    detail?: string;
    icon?: string;
    onclick: () => void;
  } = $props();
</script>

<button type="button" {onclick} {title}
        class="group w-full min-w-0 grid grid-cols-[48px_minmax(0,1fr)] items-center gap-3 p-1.5 rounded-xl text-left cursor-pointer transition-colors
               hover:bg-black/[0.04] dark:hover:bg-white/[0.06]">
  <span class="w-12 h-12 rounded-lg overflow-hidden bg-neutral-200 dark:bg-neutral-800 flex items-center justify-center">
    {#if cover}
      <CoverImg path={cover} alt="" size="thumb" class="w-full h-full object-cover" />
    {:else}
      <Icon {icon} width={20} class="text-neutral-400" />
    {/if}
  </span>
  <span class="min-w-0 flex flex-col gap-0.5">
    <span class="text-[14px] font-semibold truncate text-neutral-900 dark:text-white">{title}</span>
    <span class="text-[12.5px] truncate text-neutral-500 dark:text-[#9aa39e]">{detail}</span>
  </span>
</button>
