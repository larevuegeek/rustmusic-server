<!-- Attente de la liste des albums (0.4) : douze pochettes qui scintillent, aux marges de la grille. -->
<div class="grid grid-cols-[repeat(auto-fill,minmax(180px,1fr))] gap-x-5 gap-y-6.5 pt-3 pl-4 md:pl-8 pr-10 md:pr-14">
  {#each Array(12) as _, i (i)}
    <div class="flex flex-col">
      <div class="aspect-square rounded-[10px] overflow-hidden bg-(--rg-s2) relative">
        <div class="absolute inset-0 -translate-x-full bg-linear-to-r from-transparent via-white/40 to-transparent dark:via-white/10 animate-[shimmer_1.4s_infinite]"></div>
      </div>
      <div class="mt-3 flex flex-col gap-2">
        <div class="h-4 w-3/4 rounded-md bg-(--rg-s2) animate-pulse"></div>
        <div class="h-3 w-1/2 rounded-md bg-(--rg-s2) animate-pulse"></div>
        <div class="h-3 w-2/3 rounded-md bg-(--rg-s2) animate-pulse"></div>
      </div>
    </div>
  {/each}
</div>
