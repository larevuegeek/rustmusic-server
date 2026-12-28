<script lang="ts">
  import Icon from "@iconify/svelte";
  import LogoRustMusic from "#lib/components/ui/logo/LogoRustMusic.svelte";

  let { children } = $props();
</script>

<!-- Même habillage que l'assistant d'installation : le <main> et la feuille
     de style viennent du layout racine. -->
<div class="relative flex-1 flex flex-col overflow-hidden">
  <div
    class="absolute inset-0 pointer-events-none"
    style="background: linear-gradient(
      160deg,
      #22c55e0a 0%,
      transparent 40%,
      #22c55e08 100%
    );"
  ></div>

  <div
    class="decor-flou absolute -top-24 -left-24 w-96 h-96 rounded-full
           blur-[110px] opacity-15 pointer-events-none
           bg-emerald-500"
  ></div>

  <div
    class="decor-flou absolute -bottom-32 -right-24 w-md h-112 rounded-full
           blur-[130px] opacity-10 pointer-events-none
           bg-emerald-500"
  ></div>

  <header class="relative flex items-center justify-between px-6 md:px-10 py-5">
    <LogoRustMusic width={170} />
  </header>

  {@render children()}

  <footer
    class="relative flex items-center justify-center gap-2
           pb-5
           text-[11px]
           text-neutral-400 dark:text-neutral-600"
  >
    <Icon icon="lucide:server" width={12} />

    RustMusic Server
  </footer>
</div>
