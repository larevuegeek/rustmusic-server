<!-- Attente de la liste des artistes (0.4) : douze portraits ronds qui scintillent. -->
<div class="grid grid-cols-[repeat(auto-fill,minmax(160px,1fr))] gap-x-5 gap-y-7 pt-3 pl-4 md:pl-8 pr-10 md:pr-14">
  {#each Array(12) as _, i (i)}
    <div class="flex flex-col items-center text-center">
      <div class="w-full aspect-square rounded-full bg-(--rg-s2) relative overflow-hidden">
        <div class="absolute inset-0 animate-pulse bg-linear-to-r from-transparent via-white/40 to-transparent dark:via-white/10"></div>
      </div>
      <div class="mt-4 h-4 w-28 rounded-md bg-(--rg-s2) animate-pulse"></div>
      <div class="mt-2 h-3 w-20 rounded-md bg-(--rg-s2) animate-pulse"></div>
    </div>
  {/each}
</div>
