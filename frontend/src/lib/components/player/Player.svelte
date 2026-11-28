<!-- PLAYER SHELL — aucune logique, aucun câblage -->

<div class="flex w-full flex-col">

  <!-- PLAYER PRINCIPAL -->
  <div
    class="relative bg-white/95 dark:bg-zinc-950/90 backdrop-blur-sm
           border-t border-neutral-300/80 dark:border-white/6
           shadow-[0_-1px_4px_rgba(0,0,0,0.04)] dark:shadow-none"
  >

    <!-- ====================================================== -->
    <!-- MOBILE PLAYER < 500px                                 -->
    <!-- ====================================================== -->

    <div class="min-[500px]:hidden relative z-10">

      <!-- Progress -->
      <div class="px-3 pt-1">

        <div class="relative w-full h-1 bg-neutral-200 dark:bg-neutral-800 rounded-full">
          <div class="absolute left-0 top-0 h-full w-[35%] bg-emerald-500 rounded-full"></div>
        </div>

        <div
          class="flex justify-between text-[9px] tabular-nums
                 text-neutral-400 dark:text-neutral-500
                 mt-0.5 px-0.5"
        >
          <span>1:24</span>
          <span>4:08</span>
        </div>

      </div>


      <!-- Cover + informations -->
      <div class="flex items-center gap-2.5 px-3 pt-1">

        <div
          class="w-10 h-10 min-w-10 rounded-md overflow-hidden
                 shadow-sm ring-1 ring-black/5 dark:ring-white/10"
        >
          <img
            src="/images/no-cd.png"
            alt=""
            class="w-full h-full object-cover"
          />
        </div>

        <div class="flex-1 min-w-0">

          <div
            class="truncate text-xs font-semibold
                   text-neutral-900 dark:text-neutral-100"
          >
            Titre du morceau
          </div>

          <div
            class="truncate text-[10px]
                   text-emerald-600 dark:text-emerald-400"
          >
            Artiste
          </div>

        </div>


        <!-- Actions secondaires -->
        <div class="flex items-center gap-0.5 shrink-0">

          <!-- Like -->
          <button
            class="flex items-center justify-center rounded-full
                   w-8 h-8
                   text-neutral-500 dark:text-neutral-500
                   hover:text-neutral-700 dark:hover:text-neutral-300"
            aria-label="Aimer"
          >
            <svg
              class="w-4 h-4"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.7"
            >
              <path d="M20.8 4.6a5.5 5.5 0 0 0-7.8 0L12 5.6l-1-1a5.5 5.5 0 0 0-7.8 7.8l1 1L12 21l7.8-7.6 1-1a5.5 5.5 0 0 0 0-7.8z"/>
            </svg>
          </button>


          <!-- Queue -->
          <button
            class="flex items-center justify-center rounded-full
                   w-8 h-8
                   text-neutral-500 dark:text-neutral-500
                   hover:text-neutral-700 dark:hover:text-neutral-300"
            aria-label="File d'attente"
          >
            <svg
              class="w-4 h-4"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.7"
            >
              <path d="M4 6h12M4 12h12M4 18h7"/>
              <path d="m17 16 4 2-4 2z"/>
            </svg>
          </button>


          <!-- Lyrics -->
          <button
            class="flex items-center justify-center rounded-full
                   w-8 h-8
                   text-neutral-500 dark:text-neutral-500
                   hover:text-neutral-700 dark:hover:text-neutral-300"
            aria-label="Paroles"
          >
            <svg
              class="w-4 h-4"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.7"
            >
              <path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3z"/>
              <path d="M19 10v2a7 7 0 0 1-14 0v-2M12 19v3"/>
            </svg>
          </button>

        </div>

      </div>


      <!-- Infos techniques -->
      <div
        class="flex items-center gap-1.5 px-3 pt-1.5 pb-0.5
               text-[9px] leading-none
               text-neutral-500 dark:text-neutral-500
               overflow-x-auto whitespace-nowrap"
      >

        <span
          class="px-1 py-0.5 rounded-sm font-semibold
                 bg-emerald-500/10
                 text-emerald-600 dark:text-emerald-400"
        >
          Hi-Res
        </span>

        <span class="tabular-nums">
          24/192k
        </span>

        <span>→</span>

        <span class="tabular-nums text-emerald-600 dark:text-emerald-400/80">
          192k
        </span>

        <span
          class="px-1 py-0.5 rounded-sm font-semibold
                 text-[8px] tracking-wider uppercase
                 bg-emerald-500/10
                 text-emerald-600 dark:text-emerald-400
                 border border-emerald-500/25"
        >
          Bit Perfect
        </span>

      </div>


      <!-- Volume -->
      <div class="flex items-center justify-center gap-2 pt-1 pb-0.5">

        <svg
          class="w-4 h-4 text-neutral-500"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.7"
        >
          <path d="M11 5 6 9H2v6h4l5 4z"/>
          <path d="M15 9a4 4 0 0 1 0 6"/>
        </svg>

        <div class="w-24 h-1 bg-neutral-200 dark:bg-neutral-800 rounded-full">
          <div class="w-[70%] h-full bg-neutral-500 rounded-full"></div>
        </div>

      </div>


      <!-- Transport -->
      <div class="flex items-center justify-center gap-1 pb-2 pt-1">

        <!-- Shuffle -->
        <button
          class="flex items-center justify-center rounded-full w-8 h-8
                 text-neutral-500 dark:text-neutral-600"
        >
          ⇄
        </button>


        <!-- Previous -->
        <button
          class="flex items-center justify-center rounded-full w-9 h-9
                 text-neutral-700 dark:text-neutral-200"
        >
          <svg class="w-4 h-4" viewBox="0 0 24 24" fill="currentColor">
            <path d="M6 5h2v14H6zM18 5v14l-10-7z"/>
          </svg>
        </button>


        <!-- Play -->
        <button
          class="flex items-center justify-center rounded-full
                 w-11 h-11 mx-1
                 text-white bg-emerald-500
                 shadow-md shadow-emerald-500/20"
        >
          <svg
            class="w-4 h-4 ml-0.5"
            fill="currentColor"
            viewBox="0 0 24 24"
          >
            <path d="M8 5v14l11-7z"/>
          </svg>
        </button>


        <!-- Next -->
        <button
          class="flex items-center justify-center rounded-full w-9 h-9
                 text-neutral-700 dark:text-neutral-200"
        >
          <svg class="w-4 h-4" viewBox="0 0 24 24" fill="currentColor">
            <path d="M16 5h2v14h-2zM6 5v14l10-7z"/>
          </svg>
        </button>


        <!-- Repeat -->
        <button
          class="flex items-center justify-center rounded-full w-8 h-8
                 text-neutral-500 dark:text-neutral-600"
        >
          ↻
        </button>

      </div>

    </div>



    <!-- ====================================================== -->
    <!-- DESKTOP >= 768px                                      -->
    <!-- ====================================================== -->

    <div
      class="hidden md:flex relative z-10
             items-center justify-between
             gap-4 lg:gap-6 px-5 py-3"
    >

      <!-- GAUCHE : cover + metadata -->
      <div class="flex items-center gap-4 w-48 lg:w-72 shrink-0">

        <div
          class="w-14 h-14 min-w-14
                 lg:w-18 lg:h-18 lg:min-w-18
                 rounded-lg overflow-hidden
                 shadow-lg shadow-black/15 dark:shadow-black/40
                 ring-1 ring-black/6 dark:ring-white/8"
        >
          <img
            src="/images/no-cd.png"
            alt=""
            class="w-full h-full object-cover"
          />
        </div>


        <div class="min-w-0 flex flex-col gap-0.5">

          <div
            class="truncate text-[13px] font-semibold
                   text-neutral-900 dark:text-neutral-100"
          >
            Titre du morceau
          </div>

          <div
            class="truncate text-xs
                   text-emerald-600 dark:text-emerald-400"
          >
            Artiste
          </div>

          <div
            class="flex items-center gap-1 min-w-0
                   text-[11px]
                   text-neutral-400 dark:text-neutral-500"
          >
            <span class="truncate">
              Nom de l'album
            </span>

            <span>• 2026</span>
          </div>

        </div>

      </div>


      <!-- CENTRE -->
      <div class="flex flex-col items-center gap-2 flex-1 max-w-xl">

        <!-- Transport -->
        <div class="flex items-center gap-0.5">

          <button class="w-8 h-8 flex items-center justify-center rounded-full text-neutral-500">
            ⇄
          </button>

          <button class="w-8 h-8 flex items-center justify-center rounded-full text-neutral-500">
            −10
          </button>

          <button class="w-9 h-9 flex items-center justify-center rounded-full text-neutral-700 dark:text-neutral-200">
            <svg class="w-4 h-4" viewBox="0 0 24 24" fill="currentColor">
              <path d="M6 5h2v14H6zM18 5v14l-10-7z"/>
            </svg>
          </button>


          <button
            class="flex items-center justify-center rounded-full
                   w-10 h-10 lg:w-11 lg:h-11 mx-1
                   text-white
                   bg-emerald-500 hover:bg-emerald-400
                   shadow-md shadow-emerald-500/20"
          >
            <svg
              class="w-4.5 h-4.5 ml-0.5"
              fill="currentColor"
              viewBox="0 0 24 24"
            >
              <path d="M8 5v14l11-7z"/>
            </svg>
          </button>


          <button class="w-9 h-9 flex items-center justify-center rounded-full text-neutral-700 dark:text-neutral-200">
            <svg class="w-4 h-4" viewBox="0 0 24 24" fill="currentColor">
              <path d="M16 5h2v14h-2zM6 5v14l10-7z"/>
            </svg>
          </button>

          <button class="w-8 h-8 flex items-center justify-center rounded-full text-neutral-500">
            +10
          </button>

          <button class="w-8 h-8 flex items-center justify-center rounded-full text-neutral-500">
            ■
          </button>

          <button class="w-8 h-8 flex items-center justify-center rounded-full text-neutral-500">
            ↻
          </button>

        </div>


        <!-- Progress -->
        <div class="flex items-center gap-3 w-full">

          <span
            class="text-[10px] tabular-nums
                   text-neutral-400 dark:text-neutral-500
                   w-9 text-right shrink-0"
          >
            1:24
          </span>

          <div class="flex-1 relative">
            <div class="h-1 bg-neutral-200 dark:bg-neutral-800 rounded-full">
              <div class="h-full w-[35%] bg-emerald-500 rounded-full"></div>
            </div>
          </div>

          <span
            class="text-[10px] tabular-nums
                   text-neutral-400 dark:text-neutral-500
                   w-9 shrink-0"
          >
            4:08
          </span>

        </div>

      </div>


      <!-- DROITE -->
      <div
        class="flex items-center gap-3
               w-44 lg:w-72
               justify-end shrink-0"
      >

        <!-- Like -->
        <button class="w-8 h-8 flex items-center justify-center rounded-full text-neutral-500">
          ♡
        </button>

        <!-- Queue -->
        <button class="w-8 h-8 flex items-center justify-center rounded-full text-neutral-500">
          ☷
        </button>

        <!-- Lyrics -->
        <button class="w-8 h-8 flex items-center justify-center rounded-full text-neutral-500">
          ♪
        </button>

        <div class="w-px h-4 bg-neutral-200/80 dark:bg-neutral-700/30"></div>


        <!-- Volume -->
        <div class="flex items-center gap-2">

          <svg
            class="w-4 h-4 text-neutral-500"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.7"
          >
            <path d="M11 5 6 9H2v6h4l5 4z"/>
            <path d="M15 9a4 4 0 0 1 0 6"/>
          </svg>

          <div
            class="w-20 h-1
                   bg-neutral-200 dark:bg-neutral-800
                   rounded-full"
          >
            <div class="w-[70%] h-full bg-neutral-500 rounded-full"></div>
          </div>

        </div>

      </div>

    </div>



    <!-- ====================================================== -->
    <!-- INTERMEDIAIRE 500px → 767px                            -->
    <!-- ====================================================== -->

    <div
      class="hidden min-[500px]:flex md:hidden
             relative z-10
             flex-col gap-1.5
             px-3 py-2"
    >

      <div class="flex items-center justify-between gap-3">

        <!-- Track -->
        <div class="flex items-center gap-3 min-w-0 flex-1">

          <div
            class="w-14 h-14 min-w-14 rounded-lg overflow-hidden
                   shadow-lg shadow-black/15
                   ring-1 ring-black/6 dark:ring-white/8"
          >
            <img
              src="/images/no-cd.png"
              alt=""
              class="w-full h-full object-cover"
            />
          </div>

          <div class="min-w-0">

            <div
              class="truncate text-[13px] font-semibold
                     text-neutral-900 dark:text-neutral-100"
            >
              Titre du morceau
            </div>

            <div
              class="truncate text-xs
                     text-emerald-600 dark:text-emerald-400"
            >
              Artiste
            </div>

          </div>

        </div>


        <!-- Actions -->
        <div class="flex items-center gap-2 shrink-0">

          <button class="w-8 h-8 flex items-center justify-center rounded-full text-neutral-500">
            ♡
          </button>

          <button class="w-8 h-8 flex items-center justify-center rounded-full text-neutral-500">
            ☷
          </button>

          <button class="w-8 h-8 flex items-center justify-center rounded-full text-neutral-500">
            ♪
          </button>

        </div>

      </div>


      <!-- Controls -->
      <div class="flex flex-col items-center gap-1.5 px-1">

        <div class="flex items-center justify-center gap-1">

          <button class="w-9 h-9 flex items-center justify-center rounded-full">
            ◀
          </button>

          <button
            class="w-11 h-11 flex items-center justify-center
                   rounded-full bg-emerald-500 text-white"
          >
            ▶
          </button>

          <button class="w-9 h-9 flex items-center justify-center rounded-full">▶</button>

        </div>


        <div class="flex items-center gap-2 w-full">

          <span class="text-[10px] text-neutral-400">
            1:24
          </span>

          <div class="flex-1 h-1 bg-neutral-200 dark:bg-neutral-800 rounded-full">
            <div class="w-[35%] h-full bg-emerald-500 rounded-full"></div>
          </div>

          <span class="text-[10px] text-neutral-400">
            4:08
          </span>
        </div>
      </div>
    </div>
  </div>

  <!-- ======================================================== -->
  <!-- BARRE INFORMATIONS TECHNIQUES                             -->
  <!-- ======================================================== -->
  <div
    class="hidden min-[500px]:flex items-center gap-2
           text-[10px] leading-none
           text-neutral-500 dark:text-neutral-500
           bg-neutral-100/80 dark:bg-neutral-900/60
           border-t border-neutral-200/80 dark:border-neutral-800/30
           px-5 py-1.5"
  >

    <span
      class="px-1.5 py-0.5 rounded-sm font-semibold
             bg-emerald-500/10
             text-emerald-600 dark:text-emerald-400"
    >
      Hi-Res 24bit
    </span>

    <span
      class="px-1.5 py-0.5 rounded-sm font-semibold uppercase
             bg-neutral-200/60 dark:bg-white/6
             text-neutral-500 dark:text-neutral-400"
    >
      FLAC
    </span>

    <span class="h-2.5 w-px bg-neutral-200/80 dark:bg-neutral-700/30"></span>

    <span class="tabular-nums">
      24/192 kHz
    </span>

    <span>→</span>

    <span class="text-emerald-600 dark:text-emerald-400">
      192 kHz
    </span>

    <span
      class="px-1.5 py-0.5 rounded-sm font-semibold
             text-[9px] tracking-wider uppercase
             bg-emerald-500/10
             text-emerald-600 dark:text-emerald-400
             border border-emerald-500/25"
    >
      Bit Perfect
    </span>

    <span class="text-neutral-400 dark:text-neutral-500">
      · Périphérique audio
    </span>

    <span class="h-2.5 w-px bg-neutral-200/80 dark:bg-neutral-700/30"></span>
    <span>9216 kbps</span>
    <span>124 Mo</span>
    <span class="h-2.5 w-px bg-neutral-200/80 dark:bg-neutral-700/30"></span>


    <!-- Path -->
    <div class="flex items-center gap-1.5 min-w-0 flex-1">

      <span class="truncate block">
        /Music/Artiste/Album/morceau.flac
      </span>

    </div>


    <!-- Backend -->
    <span
      class="ml-auto shrink-0
             inline-flex items-center gap-1.5
             px-2 py-0.5 rounded-md
             text-[10px] font-semibold uppercase tracking-wider
             bg-neutral-500/10
             text-neutral-500 dark:text-neutral-400
             border border-neutral-500/20"
    >
      AUDIO
    </span>
  </div>
</div>