//! Filtres de titres des listes (Genres, Morceaux, Artistes) : genres, sans genre, décennies
//! (0 = avant 1960), niveaux de qualité, formats. Un titre est retenu s'il passe chacun des
//! filtres choisis ; plusieurs choix d'un même filtre s'additionnent. La condition SQL porte
//! sur les alias `lt` (library_tracks), `lc` (library_cache) et `la` (library_albums).

/// Avant cette décennie, une seule case dans le panneau (et dans le filtre).
const FIRST_DECADE: i64 = 1960;

/// Le niveau d'un rang de qualité (6 DSD … 2 Standard) ; mêmes clés que l'onglet Qualité.
pub fn tier_of_rank(rank: i64) -> Option<&'static str> {
    match rank {
        6 => Some("dsd"),
        5 => Some("hires"),
        4 => Some("cd"),
        3 => Some("high"),
        2 => Some("standard"),
        _ => None,
    }
}

fn rank_of_tier(tier: &str) -> Option<i64> {
    (2..=6).find(|r| tier_of_rank(*r) == Some(tier))
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct TrackFacets {
    /// Genres en minuscules.
    pub genres: Vec<String>,
    /// Seulement les titres sans genre.
    pub untagged: bool,
    pub decades: Vec<i64>,
    pub ranks: Vec<i64>,
    pub formats: Vec<String>,
}

fn items(s: Option<&str>, sep: char) -> Vec<String> {
    s.unwrap_or("").split(sep).map(str::trim).filter(|x| !x.is_empty()).map(str::to_owned).collect()
}

impl TrackFacets {
    /// Depuis les listes de la requête (virgules ; `|` pour les genres, dont un nom peut
    /// contenir une virgule) ; une valeur inconnue est ignorée.
    pub fn parse(decades: Option<&str>, tiers: Option<&str>, formats: Option<&str>) -> Self {
        let mut f = TrackFacets {
            decades: items(decades, ',').iter().filter_map(|d| d.parse::<i64>().ok()).filter(|d| *d == 0 || (*d >= 1900 && *d % 10 == 0)).collect(),
            ranks: items(tiers, ',').iter().filter_map(|t| rank_of_tier(t)).collect(),
            //Des noms de format seulement : ils vont tels quels dans la requête
            formats: items(formats, ',')
                .into_iter()
                .map(|x| x.to_ascii_uppercase())
                .filter(|x| x.len() <= 12 && x.chars().all(|c| c.is_ascii_alphanumeric()))
                .collect(),
            ..Default::default()
        };
        f.decades.sort_unstable();
        f.decades.dedup();
        f.ranks.sort_unstable();
        f.ranks.dedup();
        f.formats.sort();
        f.formats.dedup();
        f
    }

    /// Ajoute les genres (`Rock|Jazz`) et « sans genre ».
    pub fn with_genres(mut self, genres: Option<&str>, untagged: bool) -> Self {
        self.genres = items(genres, '|').into_iter().map(|g| g.to_lowercase()).collect();
        self.genres.sort();
        self.genres.dedup();
        self.untagged = untagged;
        self
    }

    pub fn is_empty(&self) -> bool {
        self.genres.is_empty() && !self.untagged && self.decades.is_empty() && self.ranks.is_empty() && self.formats.is_empty()
    }

    /// La condition SQL sur un titre ; aucune sans filtre.
    pub fn condition(&self) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        let mut parts = Vec::new();
        if self.untagged {
            parts.push("(lc.genre IS NULL OR TRIM(lc.genre) = '')".to_string());
        } else if !self.genres.is_empty() {
            //Texte libre : guillemets doublés, comme le veut SQL
            let list: Vec<String> = self.genres.iter().map(|g| format!("'{}'", g.replace('\'', "''"))).collect();
            parts.push(format!("LOWER(TRIM(lc.genre)) IN ({})", list.join(", ")));
        }
        if !self.decades.is_empty() {
            let decade = "((COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER)) / 10) * 10)";
            let mut ors = Vec::new();
            let list: Vec<String> = self.decades.iter().filter(|d| **d >= FIRST_DECADE).map(i64::to_string).collect();
            if !list.is_empty() {
                ors.push(format!("{decade} IN ({})", list.join(", ")));
            }
            if self.decades.iter().any(|d| *d < FIRST_DECADE) {
                ors.push(format!("({decade} >= 1900 AND {decade} < {FIRST_DECADE})"));
            }
            parts.push(format!("({})", ors.join(" OR ")));
        }
        if !self.ranks.is_empty() {
            let rank = crate::repository::library::library_album_repository::LibraryAlbumRepository::TRACK_QUALITY_RANK;
            parts.push(format!("{rank} IN ({})", self.ranks.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")));
        }
        if !self.formats.is_empty() {
            let list: Vec<String> = self.formats.iter().map(|f| format!("'{f}'")).collect();
            parts.push(format!("UPPER(lc.audio_format) IN ({})", list.join(", ")));
        }
        Some(parts.join(" AND "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_leniently_and_quotes_genres() {
        let f = TrackFacets::parse(Some("1990, x, 1995"), Some("cd,nope"), Some("FLAC,M P3,'x"));
        assert_eq!(f, TrackFacets { decades: vec![1990], ranks: vec![4], formats: vec!["FLAC".into()], ..Default::default() });
        let g = TrackFacets::default().with_genres(Some("Rock|Rock'n'Roll| rock "), false);
        assert_eq!(g.genres, ["rock", "rock'n'roll"]);
        assert_eq!(g.condition().unwrap(), "LOWER(TRIM(lc.genre)) IN ('rock', 'rock''n''roll')");
        assert!(TrackFacets::default().condition().is_none());
        assert!(TrackFacets::default().with_genres(None, true).condition().unwrap().contains("lc.genre IS NULL"));
    }
}
