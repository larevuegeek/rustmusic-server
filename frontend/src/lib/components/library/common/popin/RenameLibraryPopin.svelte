<script lang="ts">
  // Renommer une bibliothèque (le « Renommer » du menu Gérer de la 0.4) : PUT /api/libraries/{id}.
  import { untrack } from "svelte";
  import { invalidateAll } from "$app/navigation";
  import { t } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import Input from "$lib/components/ui/input/Input.svelte";
  import Button from "$lib/components/ui/button/Button.svelte";
  import Notice from "$lib/components/ui/alert/Notice.svelte";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import type { Library } from "$lib/types/response/library";

  let { library }: { library: Library } = $props();

  let name = $state(untrack(() => library.name));
  let errors = $state<Record<string, string>>({});
  let notice = $state<string | null>(null);
  let saving = $state(false);

  async function save(event: SubmitEvent) {
    event.preventDefault();
    errors = {};
    saving = true;
    const { result, error } = await sendJson(`/api/libraries/${library.id}`, "PUT", { name: name.trim() });
    saving = false;
    if (!result) {
      notice = error;
      return;
    }
    if (!result.valid) {
      errors = result.errors;
      return;
    }
    await invalidateAll();
    popinStore.close();
  }
</script>

<form class="flex flex-col gap-4" onsubmit={save} novalidate>
  <Input label={$t("forms.name")} name="name" bind:value={name} error={errors.name} />
  <Notice error={notice} />
  <div class="flex justify-end gap-2">
    <Button label={$t("common.cancel")} variant="ghost" onclick={() => popinStore.close()} />
    <Button type="submit" label={$t("ui.enregistrer")} icon="lucide:check" loading={saving} disabled={!name.trim()} />
  </div>
</form>
