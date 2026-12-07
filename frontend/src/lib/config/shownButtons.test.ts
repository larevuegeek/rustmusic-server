import { describe, expect, it } from "vitest";
import { hiddenButtons, toggleButton } from "./shownButtons";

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
