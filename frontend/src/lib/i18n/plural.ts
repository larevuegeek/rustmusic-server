// Forme d'un texte compté : `one` ou `other`, et en russe les clés `_one`, `_few`,
// `_many` quand le dictionnaire les a (« 1 трек », « 3 трека », « 5 треков »).

/** Langues dont le dictionnaire porte des formes `_one` / `_few` / `_many`. */
const WITH_FORMS = new Set(["ru"]);

const rules = new Map<string, Intl.PluralRules>();

function form(lang: string, n: number): Intl.LDMLPluralRule {
    let rule = rules.get(lang);
    if (!rule) rules.set(lang, (rule = new Intl.PluralRules(lang)));
    return rule.select(n);
}

/**
 * La clé à afficher pour `n`. Hors russe, singulier pour 1 seulement, comme avant
 * (« 0 titres »), ou aussi pour 0 avec `zeroIsOne` (« 0 utilisation »). En russe,
 * `<other>_few`, `<other>_many` ou `<other>_one` s'il existe, sinon `one` pour la
 * forme « one » (1, 21, 31…) et `other` pour le reste ; 1 tout seul garde `one`
 * quand il diffère de `other` (« un seul titre » ne vaut pas pour 21).
 */
export function pluralKey(lang: string, n: number, one: string, other: string, has: (key: string) => boolean, zeroIsOne = false): string {
    if (!WITH_FORMS.has(lang)) return n === 1 || (zeroIsOne && n === 0) ? one : other;
    if (n === 1 && one !== other) return one;
    const kind = form(lang, n);
    if (kind === "few" || kind === "many" || kind === "one") {
        const own = `${other}_${kind}`;
        if (has(own)) return own;
        if (kind === "one") return one;
    }
    return other;
}
