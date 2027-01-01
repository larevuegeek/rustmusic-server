use sqlx::SqlitePool;
use serde::Serialize;

use crate::core::smart_playlist::{engine, field, rules};
use crate::query::playlist::playlist_track_row::PlaylistTrackRow;
use crate::repository::playlist::playlist_repository::PlaylistRepository;

/// Un opérateur, tel que l'interface le propose.
#[derive(Debug, Serialize)]
pub struct OpInfo {
    pub key: &'static str,
    pub label: &'static str,
    /// Nombre de valeurs à saisir : 0 pour « est vide », 2 pour « entre ».
    pub arity: u8,
}

/// Le vocabulaire complet des règles, servi à l'interface.
///
/// Le décrire ici plutôt que de le recopier côté interface évite qu'un champ
/// ajouté en Rust reste invisible, ou qu'un opérateur proposé n'existe pas.
#[derive(Debug, Serialize)]
pub struct RuleVocabulary {
    pub fields: Vec<field::FieldInfo>,
    /// Opérateurs par nature de champ : `text`, `number`, `date`, `bool`, `year`.
    pub operators: std::collections::BTreeMap<String, Vec<OpInfo>>,
}

fn arity(op: rules::Op) -> u8 {
    use rules::Op::*;
    match op {
        IsEmpty | IsNotEmpty | IsTrue | IsFalse => 0,
        Between => 2,
        _ => 1,
    }
}

fn op_key(op: rules::Op) -> &'static str {
    use rules::Op::*;
    match op {
        Contains => "contains",
        NotContains => "not_contains",
        Is => "is",
        IsNot => "is_not",
        StartsWith => "starts_with",
        EndsWith => "ends_with",
        IsEmpty => "is_empty",
        IsNotEmpty => "is_not_empty",
        Eq => "eq",
        Neq => "neq",
        Gt => "gt",
        Gte => "gte",
        Lt => "lt",
        Lte => "lte",
        Between => "between",
        Before => "before",
        After => "after",
        InLast => "in_last",
        NotInLast => "not_in_last",
        IsTrue => "is_true",
        IsFalse => "is_false",
        InTopPlayed => "in_top_played",
    }
}

pub fn get_rule_vocabulary() -> RuleVocabulary {
    use field::FieldKind::*;

    let mut operators = std::collections::BTreeMap::new();
    for (name, kind) in [("text", Text), ("number", Number), ("date", Date), ("bool", Bool), ("year", Year)] {
        operators.insert(
            name.to_string(),
            rules::Op::for_kind(kind)
                .iter()
                .map(|op| OpInfo {
                    key: op_key(*op),
                    label: op.label(),
                    arity: arity(*op),
                })
                .collect(),
        );
    }

    RuleVocabulary {
        fields: field::known_fields(),
        operators,
    }
}

/// Compte les morceaux que des règles retiendraient, sans rien enregistrer.
///
/// Appelée pendant qu'on compose : voir le nombre bouger est ce qui permet de
/// comprendre une règle, bien plus qu'un intitulé.
pub async fn count_smart_playlist(
    pool: &SqlitePool,
    rules: rules::SmartRules,
    profile_id: i64,
) -> Result<i64, String> {
    engine::count(pool, &rules, engine::Scope::Profile(profile_id)).await
}

/// Rend un échantillon de ce que les règles donneraient.
pub async fn preview_smart_playlist(
    pool: &SqlitePool,
    rules: rules::SmartRules,
    profile_id: i64,
) -> Result<Vec<PlaylistTrackRow>, String> {
    engine::evaluate(pool, 0, &rules, engine::Scope::Profile(profile_id)).await
}

/// Crée une playlist intelligente.
pub async fn create_smart_playlist(
    pool: &SqlitePool,
    profile_id: i64,
    name: String,
    color: Option<String>,
    icon: Option<String>,
    rules: rules::SmartRules,
    is_mix: Option<bool>,
) -> Result<i64, String> {
    rules::validate(&rules)?;

    let json = serde_json::to_string(&rules).map_err(|e| format!("Règles : {e}"))?;

    let id = PlaylistRepository::insert_smart(
        pool,
        profile_id,
        &name,
        color.as_deref().unwrap_or("#8b5cf6"),
        icon.as_deref().unwrap_or("lucide:sparkles"),
        &json,
        is_mix.unwrap_or(false),
    )
    .await
    .map_err(|e| format!("Création : {e}"))?;

    refresh_count(pool, id, &rules).await;

    Ok(id)
}

/// Réécrit les règles d'une playlist intelligente.
pub async fn update_smart_playlist(
    pool: &SqlitePool,
    playlist_id: i64,
    name: Option<String>,
    color: Option<String>,
    icon: Option<String>,
    rules: rules::SmartRules,
) -> Result<(), String> {
    rules::validate(&rules)?;

    let json = serde_json::to_string(&rules).map_err(|e| format!("Règles : {e}"))?;

    PlaylistRepository::update_smart(pool, playlist_id, name.as_deref(), color.as_deref(), icon.as_deref(), &json)
    .await
    .map_err(|e| format!("Mise à jour : {e}"))?;

    refresh_count(pool, playlist_id, &rules).await;

    Ok(())
}

/// Lit les règles enregistrées d'une playlist.
pub async fn get_smart_playlist_rules(
    pool: &SqlitePool,
    playlist_id: i64,
) -> Result<Option<rules::SmartRules>, String> {
    let json = PlaylistRepository::find_rules(pool, playlist_id)
        .await
        .map_err(|e| format!("Lecture : {e}"))?;

    match json {
        Some(j) => serde_json::from_str(&j)
            .map(Some)
            .map_err(|e| format!("Règles illisibles : {e}")),
        None => Ok(None),
    }
}

/// Met à jour le compteur affiché dans la barre latérale.
///
/// Un échec n'interrompt rien : le compteur est un confort, et le perdre ne
/// justifie pas de refuser la création d'une playlist par ailleurs valide.
async fn refresh_count(pool: &sqlx::SqlitePool, id: i64, rules: &rules::SmartRules) {
    let Ok(n) = engine::count(pool, rules, engine::Scope::Playlist(id)).await else {
        return;
    };
    if let Err(e) = PlaylistRepository::set_track_count(pool, id, n).await {
        tracing::warn!("📋 Compteur de la playlist intelligente {id} non mis à jour : {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'interface web et l'application Android cherchent les opérateurs par nature de champ.
    #[test]
    fn every_field_kind_has_its_operators() {
        let vocabulary = serde_json::to_value(get_rule_vocabulary()).unwrap();
        for field in vocabulary["fields"].as_array().unwrap() {
            let ops = &vocabulary["operators"][field["kind"].as_str().unwrap()];
            assert!(ops.as_array().is_some_and(|ops| !ops.is_empty()), "{field}");
        }
        let keys: Vec<&str> = vocabulary["operators"]["year"].as_array().unwrap().iter().map(|op| op["key"].as_str().unwrap()).collect();
        assert!(["is", "gt", "gte", "lt", "lte", "between", "contains"].iter().all(|key| keys.contains(key)), "{keys:?}");
    }
}
