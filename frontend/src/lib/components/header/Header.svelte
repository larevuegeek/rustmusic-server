<script lang="ts">
  import Icon from "@iconify/svelte";
</script>

<header class="p-3 md:p-5 shrink-0">
  <div class="flex items-center justify-between gap-2 md:gap-4">

    <div class="flex items-center gap-2 md:gap-3 flex-1 min-w-0">

      <!-- Burger menu mobile -->
      <button
        type="button"
        class="flex md:hidden items-center justify-center h-10 w-10 rounded-full
               backdrop-blur-md transition cursor-pointer
               dark:bg-neutral-900/60 dark:border dark:border-white/10
               bg-white/70 border border-black/10
               hover:bg-white/85"
        aria-label="Menu"
      >
        <Icon
          icon="lucide:menu"
          class="h-5 w-5 dark:text-white/80 text-black/80"
        />
      </button>


      <!-- Navigation -->
      <div class="hidden sm:flex items-center gap-2">

        <!-- Retour -->
        <button
          type="button"
          class="flex items-center justify-center h-10 w-10 rounded-full
                 backdrop-blur-md transition
                 shadow-sm shadow-black/8
                 dark:shadow-[0_10px_30px_-18px_rgba(0,0,0,0.75)]
                 dark:bg-neutral-900/60 dark:border dark:border-white/10
                 dark:hover:bg-neutral-900/80 dark:hover:border-white/20
                 bg-white border border-neutral-200/90
                 hover:bg-neutral-50 hover:border-neutral-300/90
                 cursor-pointer"
          aria-label="Retour"
        >
          <Icon
            icon="lucide:chevron-left"
            class="h-5 w-5 dark:text-white/80 text-neutral-700"
          />
        </button>


        <!-- Suivant -->
        <button
          type="button"
          class="flex items-center justify-center h-10 w-10 rounded-full
                 backdrop-blur-md transition
                 shadow-sm shadow-black/8
                 dark:shadow-[0_10px_30px_-18px_rgba(0,0,0,0.75)]
                 dark:bg-neutral-900/60 dark:border dark:border-white/10
                 dark:hover:bg-neutral-900/80 dark:hover:border-white/20
                 bg-white border border-neutral-200/90
                 hover:bg-neutral-50 hover:border-neutral-300/90
                 cursor-pointer"
          aria-label="Suivant"
        >
          <Icon
            icon="lucide:chevron-right"
            class="h-5 w-5 dark:text-white/80 text-neutral-700"
          />
        </button>

      </div>


      <!-- Recherche + actions -->
      <div class="grow flex items-center justify-between gap-2 md:gap-4 min-w-0">

        <!-- Recherche -->
        <div class="w-full max-w-[420px] min-w-0">

          <div class="relative">

            <Icon
              icon="lucide:search"
              class="absolute left-3 top-1/2 -translate-y-1/2
                     h-4 w-4
                     text-neutral-400 dark:text-neutral-500
                     pointer-events-none"
            />

            <input
              type="text"
              placeholder="Rechercher..."
              class="w-full h-10
                     pl-9 pr-9
                     rounded-full
                     text-sm
                     outline-none
                     transition

                     bg-white
                     border border-neutral-200/90
                     text-neutral-800
                     placeholder:text-neutral-400

                     shadow-sm shadow-black/5

                     hover:border-neutral-300
                     focus:border-emerald-500/60
                     focus:ring-2 focus:ring-emerald-500/10

                     dark:bg-neutral-900/60
                     dark:border-white/10
                     dark:text-neutral-100
                     dark:placeholder:text-neutral-500
                     dark:hover:border-white/20"
            />

          </div>

        </div>


        <!-- Actions droite -->
        <div class="shrink-0 flex items-center gap-1 md:gap-2">

          <!-- Sleep timer -->
          <button
            type="button"
            class="hidden sm:flex items-center justify-center
                   h-10 w-10 rounded-full
                   backdrop-blur-md transition cursor-pointer

                   bg-white
                   border border-neutral-200/90
                   shadow-sm shadow-black/5

                   hover:bg-neutral-50
                   hover:border-neutral-300

                   dark:bg-neutral-900/60
                   dark:border-white/10
                   dark:hover:bg-neutral-900/80
                   dark:hover:border-white/20"
            aria-label="Minuteur"
          >
            <Icon
              icon="lucide:moon-star"
              class="h-4.5 w-4.5
                     text-neutral-600
                     dark:text-neutral-300"
            />
          </button>


          <!-- Thème -->
          <button
            type="button"
            class="flex items-center justify-center
                   h-10 w-10 rounded-full
                   backdrop-blur-md transition cursor-pointer

                   bg-white
                   border border-neutral-200/90
                   shadow-sm shadow-black/5

                   hover:bg-neutral-50
                   hover:border-neutral-300

                   dark:bg-neutral-900/60
                   dark:border-white/10
                   dark:hover:bg-neutral-900/80
                   dark:hover:border-white/20"
            aria-label="Changer le thème"
          >
            <Icon
              icon="lucide:sun"
              class="h-4.5 w-4.5
                     text-neutral-600
                     dark:text-neutral-300"
            />
          </button>


          <!-- Profil -->
          <button
            type="button"
            class="flex items-center gap-2
                   h-10
                   rounded-full
                   px-1.5 md:pr-3
                   backdrop-blur-md transition cursor-pointer

                   bg-white
                   border border-neutral-200/90
                   shadow-sm shadow-black/5

                   hover:bg-neutral-50
                   hover:border-neutral-300

                   dark:bg-neutral-900/60
                   dark:border-white/10
                   dark:hover:bg-neutral-900/80
                   dark:hover:border-white/20"
            aria-label="Profil"
          >

            <div
              class="flex items-center justify-center
                     h-7 w-7 rounded-full
                     bg-emerald-500/10
                     text-emerald-600
                     dark:text-emerald-400"
            >
              <Icon
                icon="lucide:user"
                class="h-4 w-4"
              />
            </div>

            <span
              class="hidden md:block
                     text-xs font-medium
                     text-neutral-700
                     dark:text-neutral-300"
            >
              Profil
            </span>

            <Icon
              icon="lucide:chevron-down"
              class="hidden md:block
                     h-3.5 w-3.5
                     text-neutral-400"
            />

          </button>
        </div>
      </div>
    </div>
  </div>
</header>