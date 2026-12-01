<script lang="ts">
  // ListenBrainz (0.4) : le profil relie son compte (jeton personnel), ses écoutes y sont envoyées.
  // Le serveur garde le compte par profil : GET /api/scrobble, PUT/DELETE /api/scrobble/listenbrainz.
  import Icon from "@iconify/svelte";
  import { t, lang } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import { sendOrToast } from "$lib/api/notify";
  import { activeProfil } from "$lib/stores/profil/profil.store";
  import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
  import type { ScrobbleState, ScrobbleStatus } from "$lib/types/response/online";
  import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
  import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
  import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
  import ToggleSwitch from "$lib/components/ui/input/ToggleSwitch.svelte";
  import FormInput from "$lib/components/ui/input/FormInput.svelte";
  import GhostButton from "$lib/components/ui/button/GhostButton.svelte";

  let status = $state<ScrobbleStatus | null>(null);
  let token = $state("");
  let busy = $state(false);
  let erreur = $state<string | null>(null);
  let confirmer = $state(false);

  async function load() {
    const { result } = await sendJson<ScrobbleState>("/api/scrobble");
    status = result?.data?.listenbrainz ?? null;
  }
  // Changer de profil : son propre compte
  $effect(() => {
    void $activeProfil;
    void load();
  });

  async function connect() {
    if (!token.trim()) return;
    busy = true;
    erreur = null;
    const { result, error } = await sendJson<string>("/api/scrobble/listenbrainz", "PUT", { token: token.trim() });
    busy = false;
    if (error || !result?.valid) {
      erreur = error ?? Object.values(result?.errors ?? {})[0] ?? $t("scrobble.error_token_refused");
      return;
    }
    token = "";
    await load();
    toasts.push({ type: "success", title: "ListenBrainz", message: $t("scrobble.connected_as").replace("{user}", result.data ?? status?.user_name ?? "") });
  }

  // Deux temps : le premier clic prévient (les écoutes en attente partent avec le compte).
  async function disconnect() {
    if (!confirmer) {
      confirmer = true;
      return;
    }
    confirmer = false;
    await sendOrToast("/api/scrobble/listenbrainz", "DELETE");
    status = null;
  }

  async function toggleNowPlaying() {
    if (!status) return;
    const on = !status.now_playing;
    status = { ...status, now_playing: on };
    await sendOrToast("/api/scrobble/listenbrainz/now-playing", "PUT", { on });
  }
</script>

<OptionGroup foldKey="online-listenbrainz" title="ListenBrainz" hint={$t("scrobble.group_hint")}>
  {#if status}
    <OptionBlock keywords="listenbrainz scrobble écoutes historique compte" class="flex items-center gap-3.5 px-5 py-4">
      <span class="w-10 h-10 shrink-0 rounded-xl flex items-center justify-center border bg-orange-500/12 border-orange-500/30 text-orange-600 dark:text-orange-300">
        <Icon icon="material-symbols:graphic-eq-rounded" width="22" />
      </span>
      <div class="flex-1 min-w-0">
        <p class="text-[15px] font-semibold truncate text-(--rg-tx)">
          {$t("scrobble.connected_as").replace("{user}", status.user_name)}
        </p>
        {#if confirmer}
          <p class="mt-0.5 text-[12.5px] font-medium text-red-600 dark:text-red-400 text-pretty">
            {status.pending
              ? $t("scrobble.disconnect_pending").replace("{n}", status.pending.toLocaleString($lang))
              : $t("scrobble.disconnect_kept")}
          </p>
        {:else}
          <p class="mt-0.5 text-[12.5px] text-(--rg-mu)">
            {status.pending
              ? $t("scrobble.pending").replace("{n}", status.pending.toLocaleString($lang))
              : $t("scrobble.up_to_date")}
            · <a href="https://listenbrainz.org/user/{encodeURIComponent(status.user_name)}/" target="_blank" rel="noreferrer"
                 class="font-semibold text-(--rg-gtx) hover:underline underline-offset-2">{$t("scrobble.see_profile")}</a>
          </p>
        {/if}
      </div>
      {#if confirmer}
        <GhostButton label={$t("common.cancel")} onclick={() => (confirmer = false)} />
      {/if}
      <GhostButton icon="material-symbols:link-off-rounded" label={$t("scrobble.disconnect")} danger={confirmer} onclick={disconnect} />
    </OptionBlock>
    <OptionItem title={$t("scrobble.now_playing")} desc={$t("scrobble.now_playing_desc")} keywords="listenbrainz en cours" onclick={toggleNowPlaying}>
      <ToggleSwitch checked={status.now_playing} label={$t("scrobble.now_playing")} onclick={toggleNowPlaying} />
    </OptionItem>
  {:else}
    <OptionBlock keywords="listenbrainz scrobble écoutes historique compte jeton" class="flex flex-col gap-3 px-5 py-4">
      <div>
        <p class="text-[15px] font-semibold text-(--rg-tx)">{$t("scrobble.connect_title")}</p>
        <p class="mt-0.75 text-[13px] text-(--rg-mu) text-pretty">
          {$t("scrobble.connect_desc")}
          <a href="https://listenbrainz.org/settings/" target="_blank" rel="noreferrer"
             class="font-semibold text-(--rg-gtx) hover:underline underline-offset-2">{$t("scrobble.get_token")}</a>
        </p>
      </div>
      <div class="flex flex-wrap items-center gap-2.5">
        <div class="flex-1 min-w-60">
          <FormInput id="lb_token" bind:value={token} mono password placeholder={$t("scrobble.token_placeholder")} disabled={busy}
                     invalid={!!erreur} oninput={() => (erreur = null)} onenter={connect} />
        </div>
        <GhostButton icon="material-symbols:link-rounded" label={$t("scrobble.connect")} busy={busy} disabled={!token.trim()} onclick={connect} />
      </div>
      {#if erreur}
        <p class="flex items-center gap-1.5 text-xs text-red-600 dark:text-red-400"><Icon icon="material-symbols:error-outline-rounded" width="15" />{erreur}</p>
      {/if}
    </OptionBlock>
  {/if}
  <OptionBlock keywords={$t("scrobble.privacy_title")} class="flex gap-3.5 px-5 py-4 leading-[1.25]">
    <Icon icon="material-symbols:public" width="20" class="shrink-0 mt-px text-(--rg-mu)" />
    <div class="min-w-0">
      <p class="text-[15px] font-semibold text-(--rg-tx)">{$t("scrobble.privacy_title")}</p>
      <p class="mt-0.75 text-[13px] text-(--rg-mu) text-pretty">{$t("scrobble.privacy_desc")}</p>
    </div>
  </OptionBlock>
</OptionGroup>
