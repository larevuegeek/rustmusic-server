<script lang="ts">
  import Icon from "@iconify/svelte";




  
</script>

<div
  class="py-5 px-4 md:px-10 scrollbar-app overflow-y-auto"
  style="height: calc(100vh - 250px);"
>

  <!-- ====================================================== -->
  <!-- HERO                                                   -->
  <!-- ====================================================== -->

  <div
    class="relative overflow-hidden rounded-2xl px-5 md:px-8 py-8 md:py-10 mb-8"
    style="background: linear-gradient(
      135deg,
      #22c55e08 0%,
      #22c55e15 50%,
      transparent 100%
    );"
  >

    <!-- Orbes décoratifs -->
    <div
      class="absolute -top-16 -right-16 w-64 h-64 rounded-full
             blur-[80px] opacity-20 pointer-events-none
             bg-emerald-500"
    ></div>

    <div
      class="absolute -bottom-12 left-1/4 w-48 h-48 rounded-full
             blur-[60px] opacity-10 pointer-events-none
             bg-emerald-500"
    ></div>


    <div class="relative">

      <!-- Badge -->
      <div
        class="inline-flex items-center gap-1.5
               px-2.5 py-1 rounded-full mb-5
               border border-emerald-500/20
               bg-emerald-500/10
               text-[11px] font-medium text-emerald-500"
      >
        <span
          class="w-1.5 h-1.5 rounded-full
                 bg-emerald-500 animate-pulse"
        ></span>

        Prêt à écouter
      </div>


      <!-- Titre -->
      <h1
        class="text-3xl font-bold tracking-tight
               text-neutral-800 dark:text-neutral-50
               mb-1.5"
      >
        Bonsoir, Utilisateur
      </h1>


      <!-- Sous-titre -->
      <p
        class="text-sm
               text-neutral-500 dark:text-neutral-400
               mb-7 max-w-md leading-relaxed"
      >
        Retrouvez votre musique et profitez de votre bibliothèque.
      </p>


      <!-- ================================================== -->
      <!-- ACTIONS                                            -->
      <!-- ================================================== -->

      <div class="flex items-center gap-1.5 flex-wrap">

        <!-- Lecture -->
        <button
          type="button"
          class="flex items-center gap-2
                 px-5 py-2 rounded-full
                 text-sm font-semibold
                 text-white
                 bg-gradient-to-br
                 from-emerald-500 to-emerald-600

                 shadow-lg shadow-emerald-500/20

                 hover:brightness-110
                 hover:shadow-xl
                 active:scale-[0.97]

                 transition-all duration-150
                 cursor-pointer"
        >
          <Icon icon="lucide:play" width={14} />

          Reprendre
        </button>


        <!-- Ouvrir fichier -->
        <button
          type="button"
          class="flex items-center gap-1.5
                 px-3 py-1.5 rounded-full
                 text-[11px] font-medium cursor-pointer

                 text-neutral-500 dark:text-neutral-500
                 hover:text-neutral-700 dark:hover:text-neutral-300
                 hover:bg-neutral-100 dark:hover:bg-white/8

                 active:scale-[0.97]
                 transition-all duration-150"
        >
          <Icon icon="lucide:file-audio" width={12} />

          Ouvrir un fichier
        </button>


        <!-- Ouvrir dossier -->
        <button
          type="button"
          class="flex items-center gap-1.5
                 px-3 py-1.5 rounded-full
                 text-[11px] font-medium cursor-pointer

                 text-neutral-500 dark:text-neutral-500
                 hover:text-neutral-700 dark:hover:text-neutral-300
                 hover:bg-neutral-100 dark:hover:bg-white/8

                 active:scale-[0.97]
                 transition-all duration-150"
        >
          <Icon icon="lucide:folder-open" width={12} />

          Ouvrir un dossier
        </button>


        <!-- Séparateur -->
        <div
          class="w-px h-4
                 bg-neutral-200
                 dark:bg-white/10
                 mx-1"
        ></div>


        <!-- Importer fichiers -->
        <button
          type="button"
          class="flex items-center gap-1.5
                 px-3 py-1.5 rounded-full
                 text-[11px] font-medium cursor-pointer

                 text-emerald-600/80 dark:text-emerald-400/70

                 hover:text-emerald-600 dark:hover:text-emerald-400
                 hover:bg-emerald-500/10

                 active:scale-[0.97]
                 transition-all duration-150"
        >
          <Icon icon="lucide:upload" width={12} />

          Importer des fichiers
        </button>


        <!-- Importer dossier -->
        <button
          type="button"
          class="flex items-center gap-1.5
                 px-3 py-1.5 rounded-full
                 text-[11px] font-medium cursor-pointer

                 text-emerald-600/80 dark:text-emerald-400/70

                 hover:text-emerald-600 dark:hover:text-emerald-400
                 hover:bg-emerald-500/10

                 active:scale-[0.97]
                 transition-all duration-150"
        >
          <Icon icon="lucide:folder-plus" width={12} />

          Importer un dossier
        </button>

      </div>

    </div>

  </div>



  <!-- ====================================================== -->
  <!-- STATS                                                  -->
  <!-- ====================================================== -->

  <div class="grid grid-cols-2 md:grid-cols-4 gap-3 mb-8">


    <!-- Bibliothèques -->
    <button
      type="button"
      class="group flex items-center gap-3
             p-4 rounded-xl cursor-pointer

             bg-neutral-50 dark:bg-neutral-900/50

             border
             border-neutral-200/60
             dark:border-neutral-800/60

             hover:border-neutral-300
             dark:hover:border-neutral-700

             transition-all duration-200"
    >

      <div
        class="w-10 h-10 rounded-lg
               flex items-center justify-center
               bg-emerald-500/10
               text-emerald-500"
      >
        <Icon icon="lucide:library" width={18} />
      </div>

      <div class="text-left">

        <p
          class="text-lg font-bold
                 text-neutral-900 dark:text-neutral-100"
        >
          3
        </p>

        <p
          class="text-[11px]
                 text-neutral-500 dark:text-neutral-400"
        >
          Bibliothèques
        </p>

      </div>

    </button>



    <!-- Favoris -->
    <button
      type="button"
      class="group flex items-center gap-3
             p-4 rounded-xl cursor-pointer

             bg-neutral-50 dark:bg-neutral-900/50

             border
             border-neutral-200/60
             dark:border-neutral-800/60

             hover:border-neutral-300
             dark:hover:border-neutral-700

             transition-all duration-200"
    >

      <div
        class="w-10 h-10 rounded-lg
               flex items-center justify-center
               bg-rose-500/10
               text-rose-500"
      >
        <Icon icon="lucide:heart" width={18} />
      </div>

      <div class="text-left">

        <p
          class="text-lg font-bold
                 text-neutral-900 dark:text-neutral-100"
        >
          42
        </p>

        <p
          class="text-[11px]
                 text-neutral-500 dark:text-neutral-400"
        >
          Titres likés
        </p>

      </div>

    </button>



    <!-- Récents -->
    <button
      type="button"
      class="group flex items-center gap-3
             p-4 rounded-xl cursor-pointer

             bg-neutral-50 dark:bg-neutral-900/50

             border
             border-neutral-200/60
             dark:border-neutral-800/60

             hover:border-neutral-300
             dark:hover:border-neutral-700

             transition-all duration-200"
    >

      <div
        class="w-10 h-10 rounded-lg
               flex items-center justify-center
               bg-sky-500/10
               text-sky-500"
      >
        <Icon icon="lucide:clock" width={18} />
      </div>

      <div class="text-left">

        <p
          class="text-lg font-bold
                 text-neutral-900 dark:text-neutral-100"
        >
          28
        </p>

        <p
          class="text-[11px]
                 text-neutral-500 dark:text-neutral-400"
        >
          Joués récemment
        </p>

      </div>

    </button>



    <!-- Playlists -->
    <div
      class="flex items-center gap-3
             p-4 rounded-xl

             bg-neutral-50 dark:bg-neutral-900/50

             border
             border-neutral-200/60
             dark:border-neutral-800/60"
    >

      <div
        class="w-10 h-10 rounded-lg
               flex items-center justify-center
               bg-violet-500/10
               text-violet-500"
      >
        <Icon icon="lucide:list-music" width={18} />
      </div>

      <div class="text-left">

        <p
          class="text-lg font-bold
                 text-neutral-900 dark:text-neutral-100"
        >
          7
        </p>

        <p
          class="text-[11px]
                 text-neutral-500 dark:text-neutral-400"
        >
          Playlists
        </p>

      </div>

    </div>

  </div>



  <!-- ====================================================== -->
  <!-- RECEMMENT JOUES                                        -->
  <!-- ====================================================== -->

  <div class="flex items-center justify-between mb-4">

    <div>

      <h2
        class="text-xl font-bold tracking-tight
               text-neutral-900 dark:text-neutral-100"
      >
        Récemment joués
      </h2>

      <div
        class="mt-1.5 h-0.5 w-10 rounded-full
               bg-emerald-500"
      ></div>

    </div>


    <!-- Effacer -->
    <button
      type="button"
      class="cursor-pointer
             text-xs text-neutral-400

             hover:text-neutral-600
             dark:hover:text-neutral-300

             flex items-center gap-1.5
             px-3 py-1.5 rounded-lg

             hover:bg-neutral-100
             dark:hover:bg-neutral-800

             transition-all duration-150"
    >
      <Icon icon="lucide:trash-2" width={14} />

      Effacer l'historique
    </button>

  </div>



  <!-- ====================================================== -->
  <!-- LISTE RECENTS                                          -->
  <!-- ====================================================== -->

  <div class="flex flex-col gap-1">

    <!-- Track -->
    <div
      class="group flex items-center gap-3
             px-3 py-2.5 rounded-xl

             hover:bg-neutral-100/70
             dark:hover:bg-neutral-900/70

             transition-colors"
    >

      <!-- Cover -->
      <div
        class="w-11 h-11 shrink-0 rounded-lg overflow-hidden
               bg-neutral-200 dark:bg-neutral-800"
      >
        <img
          src="/images/no-cd.png"
          alt=""
          class="w-full h-full object-cover"
        />
      </div>


      <!-- Informations -->
      <div class="flex-1 min-w-0">

        <div
          class="truncate text-sm font-medium
                 text-neutral-900 dark:text-neutral-100"
        >
          Titre du morceau
        </div>

        <div
          class="truncate text-xs
                 text-neutral-500 dark:text-neutral-400"
        >
          Artiste · Album
        </div>

      </div>


      <!-- Durée -->
      <div
        class="text-xs tabular-nums
               text-neutral-400 dark:text-neutral-500"
      >
        4:12
      </div>


      <!-- Lecture -->
      <button
        type="button"
        class="w-8 h-8 rounded-full
               flex items-center justify-center
               text-neutral-500

               opacity-0
               group-hover:opacity-100

               hover:text-emerald-500
               hover:bg-emerald-500/10

               transition-all"
        aria-label="Lecture"
      >
        <Icon icon="lucide:play" width={15} />
      </button>

    </div>


    <!-- Track -->
    <div
      class="group flex items-center gap-3
             px-3 py-2.5 rounded-xl

             hover:bg-neutral-100/70
             dark:hover:bg-neutral-900/70

             transition-colors"
    >

      <div
        class="w-11 h-11 shrink-0 rounded-lg overflow-hidden
               bg-neutral-200 dark:bg-neutral-800"
      >
        <img
          src="/images/no-cd.png"
          alt=""
          class="w-full h-full object-cover"
        />
      </div>

      <div class="flex-1 min-w-0">

        <div
          class="truncate text-sm font-medium
                 text-neutral-900 dark:text-neutral-100"
        >
          Deuxième morceau
        </div>

        <div
          class="truncate text-xs
                 text-neutral-500 dark:text-neutral-400"
        >
          Artiste · Album
        </div>

      </div>

      <div
        class="text-xs tabular-nums
               text-neutral-400 dark:text-neutral-500"
      >
        3:48
      </div>

      <button
        type="button"
        class="w-8 h-8 rounded-full
               flex items-center justify-center
               text-neutral-500

               opacity-0
               group-hover:opacity-100

               hover:text-emerald-500
               hover:bg-emerald-500/10

               transition-all"
      >
        <Icon icon="lucide:play" width={15} />
      </button>

    </div>


    <!-- Track -->
    <div
      class="group flex items-center gap-3
             px-3 py-2.5 rounded-xl

             hover:bg-neutral-100/70
             dark:hover:bg-neutral-900/70

             transition-colors"
    >

      <div
        class="w-11 h-11 shrink-0 rounded-lg overflow-hidden
               bg-neutral-200 dark:bg-neutral-800"
      >
        <img
          src="/images/no-cd.png"
          alt=""
          class="w-full h-full object-cover"
        />
      </div>

      <div class="flex-1 min-w-0">

        <div
          class="truncate text-sm font-medium
                 text-neutral-900 dark:text-neutral-100"
        >
          Troisième morceau
        </div>

        <div
          class="truncate text-xs
                 text-neutral-500 dark:text-neutral-400"
        >
          Artiste · Album
        </div>

      </div>

      <div
        class="text-xs tabular-nums
               text-neutral-400 dark:text-neutral-500"
      >
        5:03
      </div>

      <button
        type="button"
        class="w-8 h-8 rounded-full
               flex items-center justify-center
               text-neutral-500

               opacity-0
               group-hover:opacity-100

               hover:text-emerald-500
               hover:bg-emerald-500/10

               transition-all"
      >
        <Icon icon="lucide:play" width={15} />
      </button>
    </div>
  </div>
</div>