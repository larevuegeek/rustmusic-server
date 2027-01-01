//! Les règles d'une playlist intelligente, et leur traduction en requête.
//!
//! # Pourquoi filtrer en base plutôt qu'en mémoire
//! Une règle porte sur toute la bibliothèque — quatorze mille morceaux ici.
//! Les charger pour les trier en mémoire coûterait des dizaines de mégaoctets
//! à chaque affichage, et interdirait de composer avec les tags, qui sont du
//! JSON qu'on ne veut pas analyser quatorze mille fois.
//!
//! # Toute valeur est liée, jamais recopiée
//! Le texte d'une règle vient de l'utilisateur, et les noms de tags viennent
//! des fichiers. Rien de tout cela n'entre dans le texte de la requête : la
//! requête ne contient que des `?`, et les valeurs partent à côté.

use serde::{Deserialize, Serialize};

use super::field::{self, FieldKind};

/// Profondeur maximale des groupes imbriqués.
///
/// Un garde-fou, pas une limite de conception : trois niveaux couvrent tout ce
/// qui reste lisible dans une interface, et empêchent qu'un fichier de règles
/// forgé ne fasse récurser sans fin.
const MAX_DEPTH: usize = 3;

/// Nombre de règles au-delà duquel on refuse.
///
/// Là encore un garde-fou : une requête à mille conditions ne vient pas d'un
/// utilisateur qui compose une playlist.
const MAX_RULES: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Match {
    /// Toutes les conditions doivent être vraies.
    All,
    /// Au moins une condition doit l'être.
    Any,
}

/// Une condition, ou un groupe de conditions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Node {
    Group(Group),
    Rule(Rule),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    #[serde(rename = "match")]
    pub match_mode: Match,
    pub rules: Vec<Node>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub field: String,
    pub op: Op,
    /// Absente pour les opérateurs qui n'en veulent pas — « est vide », par
    /// exemple. `Value::Pair` sert l'intervalle.
    #[serde(default)]
    pub value: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Text(String),
    Number(f64),
    Pair(#[serde(deserialize_with = "bound")] f64, #[serde(deserialize_with = "bound")] f64),
}

/// Une borne d'intervalle, en nombre ou telle que saisie.
fn bound<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Bound {
        Number(f64),
        Text(String),
    }
    match Bound::deserialize(deserializer)? {
        Bound::Number(n) => Ok(n),
        Bound::Text(s) => s.trim().replace(',', ".").parse().map_err(serde::de::Error::custom),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    // Texte
    Contains,
    NotContains,
    Is,
    IsNot,
    StartsWith,
    EndsWith,
    IsEmpty,
    IsNotEmpty,
    // Nombre
    Eq,
    Neq,
    Gt,
    Gte,
    Lt,
    Lte,
    Between,
    // Date
    Before,
    After,
    /// « au cours des N derniers jours »
    InLast,
    /// « pas au cours des N derniers jours » — inclut ce qui n'a jamais servi.
    NotInLast,
    // Booléen
    IsTrue,
    IsFalse,
    /// « fait partie des N plus écoutés », sur la valeur du champ.
    ///
    /// Le seul opérateur qui ne compare pas une piste à une valeur, mais la
    /// situe dans un classement calculé sur toute la bibliothèque. C'est ce qui
    /// permet « les styles les plus écoutés » : on ne peut pas les nommer à
    /// l'avance, ils changent à mesure qu'on écoute.
    InTopPlayed,
}

impl Op {
    /// Opérateurs qui ont un sens pour une nature de champ.
    pub fn for_kind(kind: FieldKind) -> &'static [Op] {
        use Op::*;
        match kind {
            FieldKind::Text => &[
                Contains, NotContains, Is, IsNot, StartsWith, EndsWith, IsEmpty, IsNotEmpty,
                InTopPlayed,
            ],
            FieldKind::Number => &[Eq, Neq, Gt, Gte, Lt, Lte, Between, IsEmpty, IsNotEmpty],
            FieldKind::Date => &[Before, After, InLast, NotInLast, IsEmpty, IsNotEmpty],
            FieldKind::Bool => &[IsTrue, IsFalse],
            FieldKind::Year => &[
                Is, IsNot, Gt, Gte, Lt, Lte, Between, Contains, NotContains, StartsWith, EndsWith,
                IsEmpty, IsNotEmpty, InTopPlayed,
            ],
        }
    }

    pub fn label(self) -> &'static str {
        use Op::*;
        match self {
            Contains => "contient",
            NotContains => "ne contient pas",
            Is => "est",
            IsNot => "n'est pas",
            StartsWith => "commence par",
            EndsWith => "finit par",
            IsEmpty => "est vide",
            IsNotEmpty => "n'est pas vide",
            Eq => "égal à",
            Neq => "différent de",
            Gt => "supérieur à",
            Gte => "au moins",
            Lt => "inférieur à",
            Lte => "au plus",
            Between => "entre",
            Before => "avant le",
            After => "après le",
            InLast => "dans les N derniers jours",
            NotInLast => "pas depuis N jours",
            IsTrue => "est vrai",
            IsFalse => "est faux",
            InTopPlayed => "parmi les N plus écoutés",
        }
    }
}

/// Le tri et la coupe d'une playlist intelligente.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Limit {
    pub count: Option<i64>,
    /// Clé de champ, ou `random`.
    pub sort: Option<String>,
    #[serde(default)]
    pub desc: bool,
}

/// La définition complète, telle qu'elle est enregistrée.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartRules {
    #[serde(flatten)]
    pub root: Group,
    #[serde(default)]
    pub limit: Option<Limit>,
}

/// Une requête prête à exécuter : le texte, et les valeurs à lier dans l'ordre.
#[derive(Debug)]
pub struct BuiltQuery {
    pub sql: String,
    pub binds: Vec<Bind>,
}

/// Une valeur liée. Le type compte : SQLite compare un texte et un nombre
/// différemment, et lier « 4 » là où on attend 4 fausserait la comparaison.
#[derive(Debug, Clone, PartialEq)]
pub enum Bind {
    Text(String),
    Number(f64),
}

/// Construit la clause `WHERE` correspondant aux règles.
///
/// Rend une erreur explicite plutôt qu'un filtre approximatif : une règle qu'on
/// ne sait pas traduire doit se voir, pas se taire.
///
/// `scope` est la condition qui borne les morceaux visibles, sans valeur à lier : le
/// classement « parmi les N plus écoutés » se calcule sur les mêmes morceaux que le reste.
pub fn build_where(rules: &SmartRules, scope: &str) -> Result<BuiltQuery, String> {
    let total = count_rules(&rules.root);
    if total > MAX_RULES {
        return Err(format!("Trop de règles ({total}, maximum {MAX_RULES})."));
    }

    let mut binds = Vec::new();
    let sql = group_sql(&rules.root, scope, &mut binds, 0)?;
    Ok(BuiltQuery { sql, binds })
}

/// Vérifie que des règles se traduisent, avant de les enregistrer : une playlist
/// qu'on ne saurait pas évaluer ne doit pas exister.
pub fn validate(rules: &SmartRules) -> Result<(), String> {
    build_where(rules, "1=1")?;
    build_order(&rules.limit)?;
    Ok(())
}

fn count_rules(group: &Group) -> usize {
    group
        .rules
        .iter()
        .map(|n| match n {
            Node::Rule(_) => 1,
            Node::Group(g) => count_rules(g),
        })
        .sum()
}

fn group_sql(group: &Group, scope: &str, binds: &mut Vec<Bind>, depth: usize) -> Result<String, String> {
    if depth > MAX_DEPTH {
        return Err(format!("Groupes imbriqués trop profondément (maximum {MAX_DEPTH})."));
    }

    // Un groupe vide ne filtre rien. `1=1` plutôt qu'une chaîne vide : la
    // requête reste valide sans que l'appelant ait à traiter ce cas à part.
    if group.rules.is_empty() {
        return Ok("1=1".to_string());
    }

    let linking = match group.match_mode {
        Match::All => " AND ",
        Match::Any => " OR ",
    };

    let tracks: Result<Vec<String>, String> = group
        .rules
        .iter()
        .map(|n| match n {
            Node::Rule(r) => rule_sql(r, scope, binds),
            Node::Group(g) => group_sql(g, scope, binds, depth + 1),
        })
        .collect();

    Ok(format!("({})", tracks?.join(linking)))
}

fn text_value(value: &Option<Value>, op: Op) -> Result<String, String> {
    match value {
        Some(Value::Text(s)) => Ok(s.clone()),
        Some(Value::Number(n)) => Ok(n.to_string()),
        _ => Err(format!("L'opérateur « {} » attend une valeur.", op.label())),
    }
}

fn number_value(value: &Option<Value>, op: Op) -> Result<f64, String> {
    match value {
        Some(Value::Number(n)) => Ok(*n),
        // Une saisie numérique arrive parfois en texte depuis l'interface.
        // L'accepter évite de renvoyer une erreur pour un « 4 » parfaitement
        // clair.
        Some(Value::Text(s)) => s
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .map_err(|_| format!("« {s} » n'est pas un nombre.")),
        _ => Err(format!("L'opérateur « {} » attend un nombre.", op.label())),
    }
}

/// Traduit une règle. L'expression du champ n'y figure qu'une fois : pour un tag, elle
/// porte un `?`, et la répéter demanderait autant de liaisons.
fn rule_sql(rule: &Rule, scope: &str, binds: &mut Vec<Bind>) -> Result<String, String> {
    let field = field::resolve(&rule.field)
        .ok_or_else(|| format!("Champ inconnu : « {} ».", rule.field))?;

    // Le tag éventuel se lie AVANT la valeur : c'est l'ordre des `?` dans
    // l'expression finale, et l'inverser ferait chercher le tag nommé « 4 ».
    let tag_name = field.bind.clone();
    if let Some(name) = field.bind {
        binds.push(Bind::Text(name));
    }

    use Op::*;
    let e = if rule.field == "year" && matches!(rule.op, Eq | Neq | Gt | Gte | Lt | Lte | Between) { field::YEAR_NUMBER } else { field.sql.as_str() };

    let sql = match rule.op {
        // ── Texte ──
        // `LOWER` et `LIKE` ne replient la casse que de l'ASCII : `GLOB` accepte, lui,
        // les deux casses d'une lettre accentuée ou cyrillique (`[éÉ]`).
        Contains | NotContains | StartsWith | EndsWith | Is | IsNot => {
            let v = glob_text(&text_value(&rule.value, rule.op)?);
            let pattern = match rule.op {
                Contains | NotContains => format!("*{v}*"),
                StartsWith => format!("{v}*"),
                EndsWith => format!("*{v}"),
                _ => v,
            };
            binds.push(Bind::Text(pattern));
            let negation = matches!(rule.op, NotContains | IsNot);
            // Un champ NULL ne « contient » rien, mais il « ne contient pas » —
            // sans le COALESCE, la négation laisserait filer les NULL.
            format!(
                "LOWER(COALESCE({e}, '')) {}GLOB ?",
                if negation { "NOT " } else { "" }
            )
        }
        IsEmpty => format!("TRIM(CAST(COALESCE({e}, '') AS TEXT)) = ''"),
        IsNotEmpty => format!("TRIM(CAST(COALESCE({e}, '') AS TEXT)) <> ''"),

        // ── Nombre ──
        Eq | Neq | Gt | Gte | Lt | Lte => {
            let n = number_value(&rule.value, rule.op)?;
            binds.push(Bind::Number(n));
            let sign = match rule.op {
                Eq => "=",
                Neq => "<>",
                Gt => ">",
                Gte => ">=",
                Lt => "<",
                _ => "<=",
            };
            // `CAST` parce qu'un champ de tag est du texte : sans lui, « année
            // supérieure à 1990 » comparerait des chaînes.
            format!("CAST({e} AS REAL) {sign} ?")
        }
        Between => {
            let (low, high) = match &rule.value {
                Some(Value::Pair(a, b)) => (*a, *b),
                _ => return Err("L'opérateur « entre » attend deux valeurs.".to_string()),
            };
            // Bornes remises dans l'ordre : saisir 10 puis 2 est une maladresse,
            // pas une demande de résultat vide.
            let (low, high) = if low <= high { (low, high) } else { (high, low) };
            binds.push(Bind::Number(low));
            binds.push(Bind::Number(high));
            format!("CAST({e} AS REAL) BETWEEN ? AND ?")
        }

        // ── Date ──
        Before | After => {
            let v = text_value(&rule.value, rule.op)?;
            binds.push(Bind::Text(v));
            // Une date absente n'est ni avant ni après : comparer NULL rend NULL, donc faux.
            let sign = if rule.op == Before { "<" } else { ">" };
            format!("{e} {sign} ?")
        }
        InLast => {
            let days = number_value(&rule.value, rule.op)?;
            binds.push(Bind::Number(days));
            format!("{e} >= datetime('now', '-' || ? || ' days')")
        }
        NotInLast => {
            let days = number_value(&rule.value, rule.op)?;
            binds.push(Bind::Number(days));
            // Le NULL est inclus volontairement : « pas écouté depuis trente
            // jours » doit ramener ce qui ne l'a jamais été. C'est la lecture
            // qu'on attend, et l'autre ne sert à rien. Une date vide est avant toute autre.
            format!("COALESCE({e}, '') < datetime('now', '-' || ? || ' days')")
        }

        // ── Booléen ──
        IsTrue => format!("COALESCE({e}, 0) = 1"),
        IsFalse => format!("COALESCE({e}, 0) = 0"),

        // ── Classement ──
        //
        // « Les styles les plus écoutés » ne se nomment pas à l'avance : ils
        // changent à mesure qu'on écoute. La condition ne compare donc pas une
        // valeur, elle interroge un classement recalculé à chaque évaluation.
        //
        // On somme les écoutes **par valeur du champ** — toutes les pistes d'un
        // genre, pas seulement la plus jouée — puis on garde les N premières.
        // C'est ce qui distingue « les genres les plus écoutés » de « les genres
        // qui contiennent le morceau le plus écouté ».
        InTopPlayed => {
            let n = number_value(&rule.value, rule.op)?;
            if n < 1.0 {
                return Err("Le classement demande au moins un rang.".to_string());
            }

            // L'expression du champ est nommée `v` dans la sous-requête, et
            // c'est cet alias qu'on filtre, groupe et trie. Sans lui, elle
            // serait recopiée cinq fois — et un champ de tag porte un `?`, donc
            // il faudrait cinq liaisons dans le bon ordre. Une seule répétition
            // demande une seule liaison supplémentaire, celle de l'intérieur.
            if let Some(name) = tag_name {
                binds.push(Bind::Text(name));
            }
            binds.push(Bind::Number(n));

            format!(
                "{e} IN (\
                   SELECT v FROM (\
                     SELECT {e} AS v, SUM(COALESCE(lt.play_count, 0)) AS ecoutes \
                     {from} \
                     WHERE {scope} \
                     GROUP BY v \
                     HAVING v IS NOT NULL AND TRIM(CAST(v AS TEXT)) <> '' \
                     ORDER BY ecoutes DESC \
                     LIMIT ?\
                   )\
                 )",
                e = e,
                from = field::TRACK_FROM,
            )
        }
    };

    Ok(sql)
}

/// Une valeur saisie, en motif `GLOB` à comparer à un texte passé par `LOWER`.
///
/// Les jokers y sont neutralisés : sans ça, chercher « Encore * » ramènerait tout.
/// L'ASCII est mis en minuscules, comme par `LOWER` ; une autre lettre accepte ses
/// deux casses, que SQLite ne sait pas replier.
fn glob_text(v: &str) -> String {
    /// L'autre casse d'une lettre, si elle tient en un seul caractère.
    fn single(mut chars: impl Iterator<Item = char>) -> Option<char> {
        chars.next().filter(|_| chars.next().is_none())
    }

    let mut out = String::with_capacity(v.len() + 2);
    for c in v.chars() {
        if matches!(c, '*' | '?' | '[') {
            out.extend(['[', c, ']']);
        } else if c.is_ascii() {
            out.push(c.to_ascii_lowercase());
        } else {
            match (single(c.to_lowercase()), single(c.to_uppercase())) {
                (Some(low), Some(up)) if low != up => out.extend(['[', low, up, ']']),
                _ => out.push(c),
            }
        }
    }
    out
}

/// Construit la clause `ORDER BY` et la coupe.
///
/// Rendue à part : elle se place après le `WHERE` dans la requête, et ses
/// valeurs liées doivent suivre les siennes.
pub fn build_order(limit: &Option<Limit>) -> Result<(String, Vec<Bind>), String> {
    let Some(limit) = limit else {
        return Ok((String::new(), Vec::new()));
    };

    let mut binds = Vec::new();
    let mut output = String::new();

    if let Some(key) = limit.sort.as_deref() {
        if key == "random" {
            // Une playlist « au hasard » se veut différente à chaque ouverture :
            // pas de graine, c'est le propos.
            output.push_str(" ORDER BY RANDOM()");
        } else {
            let field = field::resolve(key)
                .ok_or_else(|| format!("Champ de tri inconnu : « {key} »."))?;
            if let Some(name) = field.bind {
                binds.push(Bind::Text(name));
            }
            // Les vides en dernier quel que soit le sens : c'est ce qu'on veut
            // en triant, et l'inverse n'apprend rien.
            let dir = if limit.desc { "DESC" } else { "ASC" };
            output.push_str(&format!(" ORDER BY {} {dir} NULLS LAST", field.sql));
        }
    }

    if let Some(n) = limit.count {
        if n > 0 {
            output.push_str(&format!(" LIMIT {n}"));
        }
    }

    Ok((output, binds))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_rule(field: &str, op: Op, value: Option<Value>) -> Node {
        Node::Rule(Rule {
            field: field.to_string(),
            op,
            value,
        })
    }

    fn root_rules(mode: Match, rules: Vec<Node>) -> SmartRules {
        SmartRules {
            root: Group {
                match_mode: mode,
                rules,
            },
            limit: None,
        }
    }

    /// L'application Android envoie les deux bornes de « entre » en texte, comme elles sont saisies.
    #[test]
    fn the_bounds_of_a_range_may_arrive_as_text() {
        for sent in [r#"["1945","1969"]"#, r#"[1945,1969]"#, r#"[" 1945 ",1969.0]"#] {
            let rule = format!(r#"{{"field":"year","op":"between","value":{sent}}}"#);
            let rule: Rule = serde_json::from_str(&rule).unwrap_or_else(|e| panic!("{sent} : {e}"));
            assert!(matches!(rule.value, Some(Value::Pair(low, high)) if low == 1945.0 && high == 1969.0), "{sent}");
        }
        assert!(serde_json::from_str::<Rule>(r#"{"field":"year","op":"between","value":["a","1969"]}"#).is_err());
    }

    #[test]
    fn a_text_rule_binds_its_pattern() {
        let r = root_rules(
            Match::All,
            vec![make_rule("artist", Op::Contains, Some(Value::Text("Nirvana".into())))],
        );
        let q = build_where(&r, "1=1").unwrap();
        assert!(q.sql.contains("GLOB ?"), "sql : {}", q.sql);
        assert_eq!(q.binds, vec![Bind::Text("*nirvana*".into())]);
        // La valeur ne doit jamais apparaître dans le texte de la requête.
        assert!(!q.sql.to_lowercase().contains("nirvana"));
    }

    #[test]
    fn typed_wildcards_are_neutralised() {
        // Chercher « *[?] » ne doit pas tout ramener.
        let r = root_rules(
            Match::All,
            vec![make_rule("title", Op::Contains, Some(Value::Text("*[?]É".into())))],
        );
        let q = build_where(&r, "1=1").unwrap();
        assert_eq!(q.binds, vec![Bind::Text("*[*][[][?]][éÉ]*".into())]);
    }

    #[test]
    fn negation_does_not_let_empties_through() {
        // Un champ NULL « ne contient pas » : sans COALESCE, SQLite rendrait
        // NULL, donc faux, et la règle raterait ces lignes.
        let r = root_rules(
            Match::All,
            vec![make_rule("genre", Op::NotContains, Some(Value::Text("rap".into())))],
        );
        let q = build_where(&r, "1=1").unwrap();
        assert!(q.sql.contains("COALESCE"), "sql : {}", q.sql);
        assert!(q.sql.contains("NOT GLOB"), "sql : {}", q.sql);
    }

    #[test]
    fn a_range_puts_its_bounds_in_order() {
        let r = root_rules(
            Match::All,
            vec![make_rule("rating", Op::Between, Some(Value::Pair(5.0, 2.0)))],
        );
        let q = build_where(&r, "1=1").unwrap();
        assert_eq!(q.binds, vec![Bind::Number(2.0), Bind::Number(5.0)]);
    }

    #[test]
    fn a_number_typed_as_text_is_accepted() {
        let r = root_rules(
            Match::All,
            vec![make_rule("rating", Op::Gte, Some(Value::Text("4".into())))],
        );
        let q = build_where(&r, "1=1").unwrap();
        assert_eq!(q.binds, vec![Bind::Number(4.0)]);
    }

    #[test]
    fn an_unreadable_number_is_refused_clearly() {
        let r = root_rules(
            Match::All,
            vec![make_rule("rating", Op::Gte, Some(Value::Text("beaucoup".into())))],
        );
        let err = build_where(&r, "1=1").unwrap_err();
        assert!(err.contains("n'est pas un nombre"), "message : {err}");
    }

    #[test]
    fn not_played_since_includes_never_played() {
        let r = root_rules(
            Match::All,
            vec![make_rule("last_played_at", Op::NotInLast, Some(Value::Number(30.0)))],
        );
        let q = build_where(&r, "1=1").unwrap();
        assert!(q.sql.contains("COALESCE"), "sql : {}", q.sql);
    }

    #[test]
    fn the_tag_is_bound_before_the_value() {
        // L'ordre des liaisons suit l'ordre des `?` dans le texte. L'inverser
        // ferait chercher le tag nommé « Sub Pop ».
        let r = root_rules(
            Match::All,
            vec![make_rule(
                "tag:custom:Label",
                Op::Is,
                Some(Value::Text("Sub Pop".into())),
            )],
        );
        let q = build_where(&r, "1=1").unwrap();
        assert_eq!(
            q.binds,
            vec![Bind::Text("Label".into()), Bind::Text("sub pop".into())]
        );
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let r = root_rules(
            Match::All,
            vec![make_rule("lt.title; DROP TABLE x", Op::Is, Some(Value::Text("a".into())))],
        );
        assert!(build_where(&r, "1=1").unwrap_err().contains("Champ inconnu"));
    }

    #[test]
    fn groups_nest_with_their_joiners() {
        let r = SmartRules {
            root: Group {
                match_mode: Match::All,
                rules: vec![
                    make_rule("artist", Op::Is, Some(Value::Text("A".into()))),
                    Node::Group(Group {
                        match_mode: Match::Any,
                        rules: vec![
                            make_rule("genre", Op::Is, Some(Value::Text("Rock".into()))),
                            make_rule("genre", Op::Is, Some(Value::Text("Grunge".into()))),
                        ],
                    }),
                ],
            },
            limit: None,
        };
        let q = build_where(&r, "1=1").unwrap();
        assert!(q.sql.contains(" AND "), "sql : {}", q.sql);
        assert!(q.sql.contains(" OR "), "sql : {}", q.sql);
        assert_eq!(q.binds.len(), 3);
    }

    #[test]
    fn an_empty_group_filters_nothing() {
        let q = build_where(&root_rules(Match::All, vec![]), "1=1").unwrap();
        // Une condition atomique, sans parenthèses : elle ne peut pas être
        // recoupée par la précédence d'un liant parent.
        assert_eq!(q.sql, "1=1");
        assert!(q.binds.is_empty());
    }

    #[test]
    fn endless_nesting_is_refused() {
        // Un fichier de règles forgé ne doit pas faire récurser indéfiniment.
        let mut node = Group {
            match_mode: Match::All,
            rules: vec![make_rule("title", Op::IsNotEmpty, None)],
        };
        for _ in 0..(MAX_DEPTH + 2) {
            node = Group {
                match_mode: Match::All,
                rules: vec![Node::Group(node)],
            };
        }
        let r = SmartRules {
            root: node,
            limit: None,
        };
        assert!(build_where(&r, "1=1").unwrap_err().contains("profondément"));
    }

    #[test]
    fn random_sort_is_recognised() {
        let (sql, binds) = build_order(&Some(Limit {
            count: Some(50),
            sort: Some("random".into()),
            desc: false,
        }))
        .unwrap();
        assert!(sql.contains("RANDOM()"));
        assert!(sql.contains("LIMIT 50"));
        assert!(binds.is_empty());
    }

    #[test]
    fn an_unknown_sort_field_is_refused() {
        let err = build_order(&Some(Limit {
            count: None,
            sort: Some("; DROP TABLE x".into()),
            desc: false,
        }))
        .unwrap_err();
        assert!(err.contains("tri inconnu"), "message : {err}");
    }

    #[test]
    fn the_limit_ignores_an_absurd_number() {
        // Une limite négative ne doit pas produire un `LIMIT -3` silencieux.
        let (sql, _) = build_order(&Some(Limit {
            count: Some(-3),
            sort: None,
            desc: false,
        }))
        .unwrap();
        assert!(!sql.contains("LIMIT"), "sql : {sql}");
    }

    #[test]
    fn rules_read_back_after_serialisation() {
        // Elles sont enregistrées en JSON dans la base : ce qui s'écrit doit se
        // relire à l'identique, sans quoi une playlist deviendrait illisible.
        let r = SmartRules {
            root: Group {
                match_mode: Match::Any,
                rules: vec![
                    make_rule("rating", Op::Gte, Some(Value::Number(4.0))),
                    make_rule("tag:custom:Label", Op::Is, Some(Value::Text("Sub Pop".into()))),
                    make_rule("last_played_at", Op::NotInLast, Some(Value::Number(30.0))),
                ],
            },
            limit: Some(Limit {
                count: Some(25),
                sort: Some("random".into()),
                desc: false,
            }),
        };
        let json = serde_json::to_string(&r).unwrap();
        let reread: SmartRules = serde_json::from_str(&json).unwrap();
        let a = build_where(&r, "1=1").unwrap();
        let b = build_where(&reread, "1=1").unwrap();
        assert_eq!(a.sql, b.sql);
        assert_eq!(a.binds, b.binds);
    }
}

#[cfg(test)]
mod tests_reread {
    use super::*;

    /// Les règles telles qu'elles sont réellement écrites en base.
    ///
    /// Copiées d'une playlist créée par l'interface, pas construites à la main :
    /// c'est la forme qu'il faut savoir relire pour rouvrir une playlist, et
    /// une structure fabriquée en test ne prouverait rien sur celle-là.
    const SAVED: &str = r#"{
        "match": "all",
        "rules": [{ "field": "created_at", "op": "in_last", "value": 30.0 }],
        "limit": { "count": null, "sort": "created_at", "desc": true }
    }"#;

    #[test]
    fn rules_written_by_the_ui_read_back() {
        let r: SmartRules = serde_json::from_str(SAVED).expect("relecture");
        assert_eq!(r.root.match_mode, Match::All);
        assert_eq!(r.root.rules.len(), 1);

        let Node::Rule(rule) = &r.root.rules[0] else {
            panic!("une condition, pas un groupe");
        };
        assert_eq!(rule.field, "created_at");
        assert_eq!(rule.op, Op::InLast);

        let limite = r.limit.as_ref().expect("coupe");
        assert!(limite.count.is_none());
        assert_eq!(limite.sort.as_deref(), Some("created_at"));
        assert!(limite.desc);

        // Et elles doivent rester traduisibles.
        build_where(&r, "1=1").expect("filtre");
        build_order(&r.limit).expect("tri");
    }

    #[test]
    fn a_whole_value_without_decimals_reads_back_too() {
        // L'interface envoie parfois `4` et parfois `4.0` selon qu'elle vient
        // d'une saisie ou d'une recette. Les deux doivent passer.
        for raw in [
            r#"{"match":"all","rules":[{"field":"rating","op":"gte","value":4}]}"#,
            r#"{"match":"all","rules":[{"field":"rating","op":"gte","value":4.0}]}"#,
            r#"{"match":"all","rules":[{"field":"rating","op":"gte","value":"4"}]}"#,
        ] {
            let r: SmartRules = serde_json::from_str(raw).unwrap_or_else(|e| {
                panic!("relecture de {raw} : {e}");
            });
            let q = build_where(&r, "1=1").expect("filtre");
            assert_eq!(q.binds, vec![Bind::Number(4.0)], "pour {raw}");
        }
    }

    #[test]
    fn rules_without_limit_read_back() {
        // `limit` est facultatif : une playlist enregistrée sans coupe ne doit
        // pas devenir illisible.
        let r: SmartRules =
            serde_json::from_str(r#"{"match":"any","rules":[]}"#).expect("relecture");
        assert!(r.limit.is_none());
        assert_eq!(r.root.match_mode, Match::Any);
    }
}

#[cfg(test)]
mod tests_interface_load {
    use super::*;

    /// Le corps exact que l'interface envoie à `count_smart_playlist`.
    ///
    /// La saisie passe par un champ de texte : la valeur part donc en chaîne,
    /// et `limit` est explicitement nul pour que le comptage ignore la coupe.
    #[test]
    fn the_play_count_load_translates_correctly() {
        let raw = r#"{
            "match": "all",
            "rules": [{ "field": "play_count", "op": "gt", "value": "1" }],
            "limit": null
        }"#;

        let r: SmartRules = serde_json::from_str(raw).expect("relecture");
        let q = build_where(&r, "1=1").expect("filtre");

        assert!(q.sql.contains("lt.play_count"), "sql : {}", q.sql);
        assert!(q.sql.contains('>'), "sql : {}", q.sql);
        assert_eq!(q.binds, vec![Bind::Number(1.0)]);
    }

    #[test]
    fn the_most_played_recipe_translates_correctly() {
        // Telle que le fichier de recettes la définit : la valeur y est un
        // nombre, pas une chaîne.
        let raw = r#"{
            "match": "all",
            "rules": [{ "field": "play_count", "op": "gt", "value": 0 }],
            "limit": { "count": 100, "sort": "play_count", "desc": true }
        }"#;

        let r: SmartRules = serde_json::from_str(raw).expect("relecture");
        let q = build_where(&r, "1=1").expect("filtre");
        assert_eq!(q.binds, vec![Bind::Number(0.0)]);

        let (order, _) = build_order(&r.limit).expect("tri");
        assert!(order.contains("DESC"), "ordre : {order}");
        assert!(order.contains("LIMIT 100"), "ordre : {order}");
    }
}
