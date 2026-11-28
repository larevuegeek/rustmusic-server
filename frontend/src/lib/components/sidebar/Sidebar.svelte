<script lang="ts">
    import { page } from "$app/state";
    import { goto } from "$app/navigation";
    import LogoRustMusic from "../ui/logo/LogoRustMusic.svelte";
    import SidebarItem from "./SidebarItem.svelte";
    import SidebarSeparator from "./SidebarSeparator.svelte";
    //import { t } from "$lib/i18n";
    import Icon from "@iconify/svelte";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import { libraryStore } from "$lib/stores/library/library.store";

    let singleInput: HTMLInputElement
    let multipleInput: HTMLInputElement

    const pathname = $derived(page.url.pathname);
    const profilColor = $derived('#22c55e');

    function handlOpenFile(event: Event) {
      const input = event.currentTarget as HTMLInputElement
      const file = input.files?.[0]

      if (!file) return

      console.log(file.name)
      console.log(file.size)
      console.log(file.type)
    }

    function handleOpenDirectory() {
        throw new Error("Function not implemented.");
    }

    function isActive(section: string) {
      return pathname.endsWith(`/${section}`);
    }

    function AddLibraryPopin() {
      throw new Error("Function not implemented.");
    }

    function AddPlaylistPopin() {
      throw new Error("Function not implemented.");
    }
</script>
<aside class="w-64 shrink-0 border-r border-neutral-300/70 dark:border-white/6
              h-full flex flex-col
              bg-neutral-50 dark:bg-zinc-950 md:bg-neutral-50/90 md:dark:bg-zinc-950/60 md:backdrop-blur-sm">
    
    
  <!-- Logo + Profil -->
  <div class="py-5 px-5 shrink-0 space-y-4">
    <h1 class="flex items-center justify-center">
      <LogoRustMusic width={170} />
    </h1>

    <div class="flex items-center gap-2.5 px-2 py-2 rounded-lg
                bg-white/80 dark:bg-white/3
                border border-neutral-200/80 dark:border-white/4
                shadow-sm shadow-black/3">
    </div>
  </div>

  <div class="flex-1 overflow-y-auto overflow-x-hidden px-4 pb-4 smart-scroll">

    <div class="pb-1 mb-1">
      <SidebarItem onclick={() => goto("/")} icon="mynaui:home-solid" active={pathname === '/'}> Accueil</SidebarItem>
    </div>

    <SidebarSeparator />

    <h3 class="text-[10px] font-semibold uppercase tracking-widest text-neutral-500 dark:text-neutral-500 px-2 mb-2">
      Ouvrir
    </h3>
    <div class="flex gap-1.5 px-1 mb-3">
      <button
        class="flex-1 flex items-center justify-center gap-1.5 px-2 py-2 rounded-lg cursor-pointer
               text-[11px] font-medium
               text-neutral-600 dark:text-neutral-400
               bg-white/80 dark:bg-white/3
               border border-neutral-200/80 dark:border-white/5
               hover:bg-neutral-100 dark:hover:bg-white/6
               hover:text-neutral-800 dark:hover:text-neutral-200
               hover:border-neutral-300/80 dark:hover:border-white/10
               shadow-sm shadow-black/3
               transition-all duration-150"
        onclick={() => singleInput.click()}
      >
        <Icon icon="lucide:file-audio" width="13" height="13" />
        Fichier
      </button>
      <button
        class="flex-1 flex items-center justify-center gap-1.5 px-2 py-2 rounded-lg cursor-pointer
               text-[11px] font-medium
               text-neutral-600 dark:text-neutral-400
               bg-white/80 dark:bg-white/3
               border border-neutral-200/80 dark:border-white/5
               hover:bg-neutral-100 dark:hover:bg-white/6
               hover:text-neutral-800 dark:hover:text-neutral-200
               hover:border-neutral-300/80 dark:hover:border-white/10
               shadow-sm shadow-black/3
               transition-all duration-150"
        onclick={() => multipleInput.click()}
      >
        <Icon icon="lucide:folder-plus" width="13" height="13" />
        Dossier
      </button>

      <input
        bind:this={singleInput}
        type="file"
        onchange={handlOpenFile}
        style="display:none"
      />

      <input
        bind:this={multipleInput}
        type="file"
        multiple
        onchange={handleOpenDirectory}
        style="display:none"
      />
    </div>

    <SidebarSeparator />

    <div class="mb-4">
          <div class="flex justify-between items-center mb-3 px-1">
            <h3 class="text-[10px] font-semibold uppercase tracking-widest text-neutral-500 dark:text-neutral-500">
              Bibliothèque
            </h3>
            <button
              class="w-5 h-5 flex items-center justify-center rounded
                    text-neutral-400 hover:text-green-500 cursor-pointer
                    transition-colors"
              onclick={() => popinStore.open("Créer une bibliothèque", AddLibraryPopin, {})}
              aria-label="Ajouter une bibliothèque"
            >
              <Icon icon="lucide:plus" width="13" height="13" />
            </button>
          </div>

          {#if $libraryStore.isLoading}
            <div class="px-3 py-2 text-xs text-neutral-400">
              Chargement en cours
            </div>
          {:else if $libraryStore.libraries.length === 0}
            <div class="mx-1">
              <div class="flex flex-col items-center text-center rounded-xl
                          border border-dashed border-neutral-200/80 dark:border-neutral-700/40
                          bg-neutral-50/50 dark:bg-neutral-900/30
                          px-3 py-4">
                <div class="relative mb-2.5">
                  <div class="absolute inset-0 rounded-xl blur-md scale-150 opacity-30"
                      style="background: {profilColor};"></div>
                  <div class="relative w-8 h-8 rounded-lg
                              bg-white dark:bg-neutral-800
                              border border-neutral-200/60 dark:border-neutral-700/40
                              flex items-center justify-center"
                      style="color: {profilColor};">
                    <Icon icon="lucide:library" width={14} />
                  </div>
                </div>

                <p class="text-[11px] font-medium text-neutral-600 dark:text-neutral-300 mb-2.5">
                  Aucune Bibliothèque
                </p>

                <button
                  class="w-full px-3 py-1.5 text-[10px] font-semibold rounded-lg
                        text-white cursor-pointer
                        hover:brightness-110 active:scale-[0.96]
                        shadow-sm transition-all duration-150
                        flex items-center justify-center gap-1"
                  style="background: {profilColor}; box-shadow: 0 2px 8px {profilColor}30;"
                  onclick={() => popinStore.open('Créer une biblothèque', AddLibraryPopin, {})}
                >
                  <Icon icon="lucide:plus" width={10} />
                  Créer
                </button>
              </div>
            </div>
          {:else}
            <!-- <LibrarySelector /> -->

            <SidebarItem onclick={() => goto(`/library/1/tracks`)} active={isActive("tracks")} icon="mynaui:music">Morceaux</SidebarItem>
            <SidebarItem onclick={() => goto(`/library/1/albums`)} active={isActive("albums")} icon="lucide:disc-album">Albums</SidebarItem>
            <SidebarItem onclick={() => goto(`/library/1/artists`)} active={isActive("artists")} icon="lucide:mic-2">Artistes</SidebarItem>
            <SidebarItem onclick={() => goto(`/library/1/genres`)} active={isActive("genres")} icon="lucide:tag">Genres</SidebarItem>
            <SidebarItem onclick={() => goto(`/library/1/folders`)} active={isActive("folders")} icon="lucide:folder-open">Explorateur</SidebarItem>
          {/if}
        </div>

    
    <SidebarSeparator />

    <!-- Playlists -->
    <div>
      <div class="flex justify-between items-center mb-3 px-1">
        <h3 class="text-[10px] font-semibold uppercase tracking-widest text-neutral-500 dark:text-neutral-500">
          Playlist
        </h3>
        <button
          class="w-5 h-5 flex items-center justify-center rounded
                 text-neutral-400 hover:text-green-500 cursor-pointer
                 transition-colors"
          onclick={() => popinStore.open("Playlists", AddPlaylistPopin, {})}
          aria-label="Ajouter une playlist"
        >
          <Icon icon="lucide:plus" width="13" height="13" />
        </button>
      </div>

      <!-- Liked -->
      <button
        class="group flex w-full items-center gap-3 px-2 py-1.5 rounded-lg text-left cursor-pointer
              transition-all duration-150
              {pathname === '/playlist/liked/'
                ? 'bg-green-500/10'
                : 'hover:bg-neutral-100/80 dark:hover:bg-white/4'}"
        onclick={() => goto('/playlist/liked/')}
      >
        <div class="w-9 h-9 rounded-lg flex items-center justify-center shrink-0
                    bg-linear-to-br from-rose-500/15 to-pink-500/25
                    border border-rose-500/15">
          <Icon icon="mynaui:heart-solid" width="16" height="16"
                class="text-rose-400" />
        </div>
        <div class="min-w-0 flex-1">
          <div class="font-medium text-[13px] truncate text-neutral-800 dark:text-neutral-200">
            Titres likés
          </div>
          <div class="text-[11px] truncate text-neutral-400 dark:text-neutral-500">0 titre</div>
        </div>
      </button>

      <!-- Recent -->
      <button
        class="group flex w-full items-center gap-3 px-2 py-1.5 rounded-lg text-left cursor-pointer
               transition-all duration-150
               {pathname === '/playlist/recent/'
                 ? 'bg-green-500/10'
                 : 'hover:bg-neutral-100/80 dark:hover:bg-white/4'}"
        onclick={() => goto("/playlist/recent")}
      >
        <div class="w-9 h-9 rounded-lg flex items-center justify-center shrink-0
                    bg-linear-to-br from-sky-500/15 to-cyan-500/25
                    border border-sky-500/15">
          <Icon icon="mynaui:clock-8" width="16" height="16"
                class="text-sky-400" />
        </div>
        <div class="min-w-0 flex-1">
          <div class="font-medium text-[13px] truncate text-neutral-800 dark:text-neutral-200">
            Récemment joués
          </div>
          <div class="text-[11px] truncate text-neutral-400 dark:text-neutral-500">0 titre</div>
        </div>
      </button>

      <!-- Custom playlists
      {#each $playlistStore.playlists as playlist (playlist.id)}
        <PlaylistItem {playlist} />
      {/each}
       -->
    </div>
  </div>

</aside>