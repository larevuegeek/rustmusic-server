<script lang="ts">
  // Champ de formulaire des réglages du serveur (compte, utilisateurs, e-mail…), habillé
  // comme les saisies de la 0.4 (FormInput) : intitulé au-dessus, aide ou erreur dessous.
  import Icon from "@iconify/svelte";

  let {
    label,
    name,
    value = $bindable(""),
    type = "text",
    autocomplete = "off",
    inputmode,
    placeholder = "",
    hint = null,
    error = null,
    disabled = false,
    required = false,
    mono = false,
    oninput,
  }: {
    label: string;
    name: string;
    value?: string;
    type?: "text" | "email" | "password" | "number";
    autocomplete?: AutoFill;
    inputmode?: "numeric" | "text" | "email";
    placeholder?: string;
    hint?: string | null;
    error?: string | null;
    disabled?: boolean;
    required?: boolean;
    mono?: boolean;
    oninput?: () => void;
  } = $props();
</script>

<label class="flex flex-col gap-1.5 min-w-0" for="rg-{name}">
  <span class="px-0.5 text-[12px] font-bold uppercase tracking-[0.08em] text-(--rg-mu)">{label}</span>
  <input
    id="rg-{name}"
    {name}
    {type}
    {autocomplete}
    {inputmode}
    {placeholder}
    {disabled}
    {required}
    bind:value
    {oninput}
    aria-invalid={!!error}
    class="w-full h-11 px-4 rounded-xl text-sm outline-none transition-colors disabled:opacity-60
           bg-(--rg-champ) text-(--rg-tx) placeholder:text-(--rg-ph) border
           {error ? 'border-red-500/60 focus:border-red-500' : 'border-(--rg-bd) hover:border-(--rg-bd2) rg-field'}
           {mono ? 'font-mono text-[13px]' : ''}"
  />
  {#if error}
    <span class="flex items-start gap-1.5 px-0.5 text-xs text-red-600 dark:text-red-400" role="alert">
      <Icon icon="material-symbols:error-outline-rounded" width="15" class="shrink-0" />{error}
    </span>
  {:else if hint}
    <span class="px-0.5 text-xs text-(--rg-mu)">{hint}</span>
  {/if}
</label>
