<script lang="ts">
  // Bouton principal et menu « Gérer » de l'en-tête de bibliothèque (0.4). Sans action
  // fournie par la page, le bouton principal est « Ajouter un dossier » : sur le serveur,
  // la gestion des dossiers (explorateur du serveur), réservée aux administrateurs.
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import Icon from "@iconify/svelte";
  import { t } from "$lib/i18n/i18n";
  import Menu from "$lib/components/ui/menu/Menu.svelte";
  import LibraryManageMenu from "./LibraryManageMenu.svelte";
  import { libraryStore } from "$lib/stores/library/library.store";
  import type { Library, LibraryDir } from "$lib/types/response/library";
  import type { ActionEntete } from "$lib/stores/library/libraryHeader";

  let { library, dirs = [], action: principale = null }: {
    library: Library;
    dirs?: LibraryDir[];
    /** Fourni par la page (« Tout lire », « Mix aléatoire ») : remplace « Ajouter un dossier ». */
    action?: ActionEntete | null;
  } = $props();

  const isAdmin = $derived(page.data.me?.user.role === "admin");
  const tasks = $derived($libraryStore.tasks);
  // Une tâche de cette bibliothèque tourne : la roue remplace les trois points.
  const occupe = $derived(
    (!!tasks?.running && [tasks["import-progress"], tasks["rescan-progress"]].some((e) => e?.library_id === library.id))
      || [tasks?.["album-cover-progress"], tasks?.["artist-image-progress"]].some((p) => !!p && p.current < p.total),
  );

  let lecture = $state(false);
  async function start() {
    if (!principale || lecture) return;
    lecture = true;
    try {
      await principale.lancer();
    } finally {
      lecture = false;
    }
  }

  let ouvert = $state(false);
</script>

<div class="flex items-center gap-2 shrink-0">
  {#if principale || isAdmin}
    <button
      type="button"
      class="h-10 pl-3 pr-4 rounded-[10px] flex items-center gap-2 text-sm font-bold whitespace-nowrap cursor-pointer transition-colors
             bg-(--rg-g) text-(--rg-on-g) hover:bg-[#34d673]"
      onclick={() => (principale ? start() : goto(`/library/${library.id}/manage`))}
    >
      {#if principale}
        <Icon icon={lecture ? "material-symbols:progress-activity" : principale.icone} width="20" class={lecture ? "animate-spin" : ""} />
        <span class="max-sm:hidden">{$t(principale.cle)}</span>
      {:else}
        <Icon icon="material-symbols:add-rounded" width="20" />
        <span class="max-sm:hidden">{$t("library_head.add_folder")}</span>
      {/if}
    </button>
  {/if}

  <div class="relative">
    <button
      type="button"
      aria-expanded={ouvert}
      class="h-10 pl-3 pr-4 rounded-[10px] flex items-center gap-2 text-sm font-semibold whitespace-nowrap cursor-pointer transition-colors border
             {ouvert ? 'text-(--rg-tx) border-(--rg-bd2) bg-(--rg-carte)' : 'text-(--rg-tx2) border-(--rg-bd2) hover:text-(--rg-tx) hover:bg-(--rg-carte)'}"
      onclick={() => (ouvert = !ouvert)}
    >
      <Icon icon={occupe ? "material-symbols:progress-activity" : "material-symbols:more-horiz"} width="20" class={occupe ? "animate-spin" : ""} />
      {$t("library_head.manage")}
    </button>

    <Menu bind:open={ouvert} class="w-85 max-w-[calc(100vw-2rem)] p-0! overflow-hidden rounded-2xl! dark:bg-linear-to-b dark:from-[#1c2220] dark:to-[#161a18]">
      <LibraryManageMenu {library} {dirs} onclose={() => (ouvert = false)} />
    </Menu>
  </div>
</div>
