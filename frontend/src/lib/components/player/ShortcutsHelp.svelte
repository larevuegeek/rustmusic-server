<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import { FIXED_SHORTCUTS, SHORTCUT_ACTIONS, isMac, resolveShortcuts } from "$lib/config/shortcuts";
    import { settingsStore } from "$lib/stores/settings/settings.store";

    // Les raccourcis clavier (touche « ? ») : ceux choisis dans les réglages, puis les touches fixes.
    const FLECHES: Record<string, string> = { ArrowRight: "→", ArrowLeft: "←", ArrowUp: "↑", ArrowDown: "↓" };
    const libelle = (binding: string) =>
        binding
            .split("+")
            .map((p) => (p === "Mod" ? (isMac() ? "⌘" : "Ctrl") : p === "Space" ? $t("settings.key_space") : (FLECHES[p] ?? p)))
            .join(" + ");
    const SHORTCUTS = $derived.by<[string, string][]>(() => {
        const touches = resolveShortcuts($settingsStore.shortcuts);
        return [
            ...SHORTCUT_ACTIONS.map(({ action, labelKey }): [string, string] => [touches[action].map(libelle).join(" / "), $t(labelKey)]),
            ...FIXED_SHORTCUTS.map(({ key, labelKey }): [string, string] => [key, $t(labelKey)]),
        ];
    });
</script>

<dl class="grid grid-cols-[8rem_1fr] gap-y-2 text-sm">
    {#each SHORTCUTS as [keys, action] (action)}
        <dt><kbd class="px-1.5 py-0.5 rounded-md text-xs font-mono bg-neutral-100 dark:bg-neutral-800 border border-neutral-200 dark:border-neutral-700">{keys}</kbd></dt>
        <dd class="text-neutral-600 dark:text-neutral-300">{action}</dd>
    {/each}
</dl>
