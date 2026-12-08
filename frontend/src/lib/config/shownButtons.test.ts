import { describe, expect, it } from "vitest";
import { hiddenButtons, isButtonChecked, isButtonShown, toggleButton, toggleShown } from "./shownButtons";

describe("hiddenButtons", () => {
  it("ne retient que les clés connues", () => {
    expect([...hiddenButtons('["player_like","inconnu"]')]).toEqual(["player_like"]);
    expect(hiddenButtons("pas du json").size).toBe(0);
    expect(hiddenButtons(null).size).toBe(0);
  });

  it("masque puis réaffiche", () => {
    const masque = toggleButton("[]", "topbar_mini");
    expect(masque).toBe('["topbar_mini"]');
    expect(toggleButton(masque, "topbar_mini")).toBe("[]");
  });
});

describe("isButtonShown", () => {
  const s = (hidden: string[], extra: Record<string, string> = {}) => ({ hidden_buttons: JSON.stringify(hidden), ...extra });

  it("lit l'ancien réglage des boutons qui en ont un", () => {
    expect(isButtonShown(s([], { show_sleep_timer: "false" }), "topbar_sleep")).toBe(false);
    expect(toggleShown(s([], { show_sleep_timer: "false" }), "topbar_sleep")).toEqual(["show_sleep_timer", "true"]);
    expect(toggleShown(s([]), "topbar_search")).toEqual(["hidden_buttons", '["topbar_search"]']);
  });

  it("garde toujours l'accès aux réglages", () => {
    expect(isButtonShown(s(["topbar_profile"]), "topbar_profile")).toBe(true);
    expect(toggleShown(s([]), "topbar_profile")).toBeNull();
  });

  it("masque les boutons du pied avec lui, sans oublier leur choix", () => {
    const pied = s(["expanded_footer"]);
    expect(isButtonShown(pied, "expanded_rescan")).toBe(false);
    expect(isButtonChecked(pied, "expanded_rescan")).toBe(true);
    expect(isButtonShown(s([]), "expanded_rescan")).toBe(true);
  });
});
