//! Saut temporel DLNA d'un flux converti au fil de l'eau.
//!
//! Un flux transcodé n'a pas de taille connue : pas de saut à l'octet (`Range`). On
//! annonce à la place le saut par le temps (`DLNA.ORG_OP=10`) : pour un `Seek`, le
//! lecteur redemande le flux avec `TimeSeekRange.dlna.org: npt=<début>-[<fin>]`, on le
//! transcode depuis ce point (`StreamOptions::start_seconds`) et on répond (statut 200)
//! `TimeSeekRange.dlna.org: npt=<début>-<fin>/<durée>`.
//!
//! Les temps NPT s'écrivent en secondes (`62.5`) ou en `h:mm:ss[.sss]` (`0:01:02.500`).

use axum::http::{HeaderMap, HeaderValue};

/// En-tête de requête et de réponse du saut temporel.
pub const TIME_SEEK_HEADER: &str = "TimeSeekRange.dlna.org";

/// Plage demandée par le lecteur, en secondes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeSeek {
    pub start: f64,
    /// Fin demandée ; le flux va de toute façon jusqu'au bout de la piste.
    pub end: Option<f64>,
}

/// Le saut demandé par la requête, s'il y en a un et qu'il est lisible.
pub fn requested(headers: &HeaderMap) -> Option<TimeSeek> {
    parse_range(headers.get(TIME_SEEK_HEADER)?.to_str().ok()?)
}

/// `npt=<début>-[<fin>]` (une durée `/…` éventuelle est ignorée). Un début absent ou
/// `now` n'a pas de sens pour un fichier : refusé.
pub fn parse_range(value: &str) -> Option<TimeSeek> {
    let value = value.trim();
    let range = value.get(..4).filter(|prefix| prefix.eq_ignore_ascii_case("npt="))
        .map(|_| &value[4..])?;
    let range = range.split('/').next()?.trim();
    let (start, end) = range.split_once('-')?;
    let start = parse_time(start)?;
    let end = match end.trim() {
        "" => None,
        end => Some(parse_time(end)?).filter(|end| *end > start),
    };
    Some(TimeSeek { start, end })
}

/// Un temps NPT : secondes (`62.5`) ou `h:mm:ss[.sss]` (heures sur autant de chiffres
/// qu'il faut, `mm:ss` accepté).
pub fn parse_time(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit() || b == b':' || b == b'.') {
        return None;
    }
    let parts: Vec<&str> = text.split(':').collect();
    let seconds = match parts.as_slice() {
        [s] => s.parse::<f64>().ok()?,
        [m, s] => m.parse::<u64>().ok()? as f64 * 60.0 + sixty(s)?,
        [h, m, s] => h.parse::<u64>().ok()? as f64 * 3600.0 + (m.parse::<u64>().ok().filter(|m| *m < 60)? as f64) * 60.0 + sixty(s)?,
        _ => return None,
    };
    seconds.is_finite().then_some(seconds)
}

/// Secondes d'une forme `h:mm:ss` : moins de 60.
fn sixty(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|s| *s < 60.0)
}

/// Valeur de l'en-tête de réponse : `npt=<début>-<fin>/<durée>`, ou `npt=<début>-/*` sans
/// durée connue. La fin est celle de la piste : le flux va jusqu'au bout.
pub fn response_value(start: f64, duration: Option<f64>) -> String {
    match duration.filter(|d| *d > 0.0) {
        Some(duration) => format!("npt={}-{}/{}", npt(start), npt(duration), npt(duration)),
        None => format!("npt={}-/*", npt(start)),
    }
}

/// Le départ dépasse-t-il la piste ? (réponse 416)
pub fn beyond_end(seek: &TimeSeek, duration: Option<f64>) -> bool {
    duration.is_some_and(|duration| duration > 0.0 && seek.start >= duration)
}

/// Ajoute l'en-tête de réponse.
pub fn answer(headers: &mut HeaderMap, start: f64, duration: Option<f64>) {
    if let Ok(value) = HeaderValue::from_str(&response_value(start, duration)) {
        headers.insert(TIME_SEEK_HEADER, value);
    }
}

fn npt(seconds: f64) -> String {
    format!("{:.3}", seconds.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_seconds_and_clock_times() {
        assert_eq!(parse_range("npt=62.5-"), Some(TimeSeek { start: 62.5, end: None }));
        assert_eq!(parse_range("NPT=0:01:02.500-"), Some(TimeSeek { start: 62.5, end: None }));
        assert_eq!(parse_range("npt=00:01:02.500-00:02:00.000"), Some(TimeSeek { start: 62.5, end: Some(120.0) }));
        assert_eq!(parse_range("npt=10-20/286"), Some(TimeSeek { start: 10.0, end: Some(20.0) }));
        assert_eq!(parse_range(" npt=1:00:00- "), Some(TimeSeek { start: 3600.0, end: None }));
        assert_eq!(parse_range("npt=0-"), Some(TimeSeek { start: 0.0, end: None }));
        // Fin avant le début : ignorée.
        assert_eq!(parse_range("npt=30-10"), Some(TimeSeek { start: 30.0, end: None }));
    }

    #[test]
    fn refuses_what_a_file_cannot_honour() {
        for bad in ["", "npt=", "npt=-30", "npt=now-", "bytes=0-100", "npt=1:75:00-", "npt=0:00:61-", "npt=abc-", "npt=-1-", "npt=1:2:3:4-"] {
            assert_eq!(parse_range(bad), None, "{bad}");
        }
        assert_eq!(parse_time("1e3"), None);
    }

    #[test]
    fn answers_with_the_served_range_and_the_duration() {
        assert_eq!(response_value(62.5, Some(286.0)), "npt=62.500-286.000/286.000");
        assert_eq!(response_value(10.0, None), "npt=10.000-/*");
        let seek = TimeSeek { start: 300.0, end: None };
        assert!(beyond_end(&seek, Some(286.0)));
        assert!(!beyond_end(&seek, None));

        let mut headers = HeaderMap::new();
        headers.insert(TIME_SEEK_HEADER, HeaderValue::from_static("npt=0:00:05-"));
        assert_eq!(requested(&headers), Some(TimeSeek { start: 5.0, end: None }));
        answer(&mut headers, 5.0, Some(60.0));
        assert_eq!(headers["timeseekrange.dlna.org"], "npt=5.000-60.000/60.000");
    }
}
