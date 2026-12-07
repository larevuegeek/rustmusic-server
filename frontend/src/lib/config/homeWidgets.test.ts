import { describe, expect, it } from "vitest";
import { hiddenWidgets, widgetOrder } from "./homeWidgets";

describe("widgetOrder", () => {
  it("sans ordre enregistré, l'ordre par défaut", () => {
    expect(widgetOrder(null)).toEqual(["resume", "for_you", "custom_mixes", "decades", "playlists", "genres", "recently_added", "recently_played"]);
  });

  it("garde l'ordre enregistré et place les blocs absents", () => {
    // Doublon et clé inconnue écartés ; chaque bloc absent suit celui qui le précède par défaut.
    expect(widgetOrder('["genres","resume","inconnu","genres","playlists"]'))
      .toEqual(["genres", "recently_added", "recently_played", "resume", "for_you", "custom_mixes", "decades", "playlists"]);
    // Un nouveau bloc (ici « decades ») prend sa place dans un ordre déjà personnalisé.
    expect(widgetOrder('["playlists","resume","for_you","custom_mixes","genres","recently_added","recently_played"]'))
      .toEqual(["playlists", "resume", "for_you", "custom_mixes", "decades", "genres", "recently_added", "recently_played"]);
    expect(widgetOrder("pas du json")).toHaveLength(8);
  });
});

describe("hiddenWidgets", () => {
  it("ne retient que les clés connues", () => {
    expect(hiddenWidgets('["genres","inconnu"]')).toEqual(["genres"]);
    expect(hiddenWidgets("{}")).toEqual([]);
  });
});
