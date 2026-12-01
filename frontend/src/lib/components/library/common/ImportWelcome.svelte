<script lang="ts">
  // Bibliothèque encore vide (0.4) : bandeau, import en cours, et la façon d'importer.
  // Sur le serveur, la musique vient de ses dossiers : « Ajouter un dossier » mène à
  // la gestion (explorateur du serveur), réservée aux administrateurs ; l'import de
  // fichiers de l'appareil n'existe pas ici.
  import Icon from "@iconify/svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { t } from "$lib/i18n/i18n";
  import DiscWatermark from "$lib/components/ui/deco/DiscWatermark.svelte";
  import { libraryStore } from "$lib/stores/library/library.store";
  import { ONGLETS_BIBLIOTHEQUE } from "$lib/config/libraryTabs";
  import type { Library } from "$lib/types/response/library";

  let { library, section: cleSection = null }: { library: Library; section?: string | null } = $props();

  const FORMATS = ["FLAC", "MP3", "M4A", "AAC", "OGG", "Opus", "WAV", "AIFF", "DSF", "DFF"];

  const isAdmin = $derived(page.data.me?.user.role === "admin");
  const section = $derived(ONGLETS_BIBLIOTHEQUE.find((o) => o.key === cleSection) ?? null);
  const tasks = $derived($libraryStore.tasks);
  const enCours = $derived(tasks?.running ? (tasks["import-start"]?.directory ?? tasks["import-listing"]?.directory ?? "") : null);
</script>

<div class="h-full overflow-y-auto overscroll-contain scrollbar-app py-6 px-4 md:px-10 select-none">
  <div class="@container max-w-[1100px] mx-auto flex flex-col gap-6 pb-10">

    <!-- ─── Bandeau ─── -->
    <section class="relative overflow-hidden rounded-[24px] p-8 md:p-12 text-white">
      <div class="hero-vert absolute inset-0 pointer-events-none" aria-hidden="true"></div>
      <DiscWatermark class="absolute -right-24 -top-24 w-[420px] h-[420px] max-md:hidden" />

      <div class="relative flex flex-col gap-4 max-w-2xl">
        <p class="flex flex-wrap items-center gap-2 text-[13px] font-semibold uppercase tracking-[0.08em] text-[#6ee7a0]">
          <Icon icon="material-symbols:library-music-outline-rounded" width="18" />
          {$t("import_page.kicker_empty")}
          <span class="normal-case tracking-normal font-medium text-white/75">· {library.name}</span>
          {#if section}
            <span class="ml-1 normal-case tracking-normal font-medium px-2 py-0.5 rounded-full bg-white/10 border border-white/15 text-white/80">
              {$t("import_page.then", { section: $t(section.labelKey) })}
            </span>
          {/if}
        </p>
        <h1 class="text-[40px] md:text-[48px] font-extrabold tracking-[-0.03em] leading-[1.05]">{$t("import_page.title")}</h1>
        <p class="text-[16px] leading-relaxed text-white/75 max-w-xl">{$t("import_page.subtitle")}</p>
      </div>
    </section>

    <!-- ─── Import déjà lancé ─── -->
    {#if enCours !== null}
      <div class="flex items-center gap-3 p-4 rounded-2xl bg-(--rg-carte) border border-(--rg-gbd)">
        <Icon icon="lucide:loader-2" width="20" class="animate-spin text-(--rg-g) shrink-0" />
        <span class="flex-1 min-w-0">
          <b class="block text-sm text-(--rg-tx)">{$t("import_page.running")}</b>
          <span class="block text-xs font-mono truncate text-(--rg-mu)">{enCours}</span>
        </span>
      </div>
    {/if}

    <!-- ─── Importer : un dossier du serveur ─── -->
    {#if isAdmin}
      <button type="button" class="carte group relative overflow-hidden flex flex-col gap-4 p-7 rounded-[20px] text-left cursor-pointer bg-(--rg-g) text-(--rg-on-g)"
              onclick={() => goto(`/library/${library.id}/manage`)}>
        <span class="absolute top-5 right-5 px-2.5 py-1 rounded-full text-[11px] font-bold uppercase tracking-wider bg-black/15">{$t("import_page.recommended")}</span>
        <span class="w-14 h-14 rounded-2xl flex items-center justify-center bg-black/12">
          <Icon icon="material-symbols:create-new-folder-outline-rounded" width="30" />
        </span>
        <span class="flex flex-col gap-1.5">
          <b class="text-[22px] font-extrabold tracking-[-0.015em]">{$t("import_page.folder_title")}</b>
          <span class="text-[14px] leading-relaxed opacity-80 max-w-md">{$t("import_page.folder_desc")}</span>
        </span>
        <Icon icon="material-symbols:arrow-forward-rounded" width="26" class="absolute bottom-6 right-6 transition-transform group-hover:translate-x-1" />
      </button>
    {:else}
      <div class="flex items-center gap-3 p-5 rounded-2xl bg-(--rg-carte) border border-(--rg-bd)">
        <span class="w-10 h-10 shrink-0 rounded-xl flex items-center justify-center bg-(--rg-gbg) text-(--rg-g)">
          <Icon icon="material-symbols:admin-panel-settings-outline-rounded" width="22" />
        </span>
        <p class="text-sm text-(--rg-tx2)">{$t("server.lib_empty_ask_admin")}</p>
      </div>
    {/if}

    <!-- ─── Ce qui se passe ensuite ─── -->
    <div class="grid grid-cols-1 @3xl:grid-cols-3 gap-3">
      {#each [
        { icone: "material-symbols:sell-outline-rounded", texte: $t("import_page.feat_tags") },
        { icone: "material-symbols:monitoring-rounded", texte: $t("import_page.feat_live") },
        { icone: "material-symbols:stop-circle-outline-rounded", texte: $t("import_page.feat_stop") },
      ] as point (point.icone)}
        <div class="flex items-center gap-3 p-4 rounded-2xl bg-(--rg-creux) border border-(--rg-line)">
          <span class="w-9 h-9 shrink-0 rounded-xl flex items-center justify-center bg-(--rg-gbg) text-(--rg-g)">
            <Icon icon={point.icone} width="20" />
          </span>
          <span class="text-[13.5px] leading-snug text-(--rg-tx2)">{point.texte}</span>
        </div>
      {/each}
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <span class="text-xs font-semibold uppercase tracking-[0.08em] text-(--rg-mu2) mr-1">{$t("import_page.formats")}</span>
      {#each FORMATS as f (f)}
        <span class="px-2 py-0.5 rounded-md font-mono text-[11px] font-semibold bg-(--rg-s2) text-(--rg-tx2)">{f}</span>
      {/each}
    </div>
  </div>
</div>

<style>
  .carte {
    transition: transform 160ms ease, box-shadow 160ms ease, border-color 160ms ease;
  }
  .carte:hover {
    transform: translateY(-2px);
    box-shadow: 0 14px 34px -16px rgba(0, 0, 0, 0.45);
  }
  @media (prefers-reduced-motion: reduce) {
    .carte:hover { transform: none; }
  }
</style>
