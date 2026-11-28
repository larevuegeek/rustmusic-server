//! Prédicats de validation de dates, plus les fonctions de parsing quand
//! on a besoin de la valeur typée chrono.

use chrono::{DateTime, NaiveDate, Utc};

/// Date ISO `AAAA-MM-JJ` valide ?
pub fn validate_iso_date(value: &str) -> bool {
    parse_iso_date(value).is_some()
}

/// Horodatage RFC 3339 (`2026-08-18T14:32:00Z`) valide ?
pub fn validate_iso_datetime(value: &str) -> bool {
    parse_iso_datetime(value).is_some()
}

/// Parse une date ISO `AAAA-MM-JJ`.
pub fn parse_iso_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

/// Parse un horodatage RFC 3339 en UTC.
pub fn parse_iso_datetime(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .map(|dt| dt.with_timezone(&Utc))
        .ok()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_date_valid_only() {
        assert!(validate_iso_date("2026-08-18"));
        assert!(!validate_iso_date("2026-13-01"));
        assert!(!validate_iso_date("18/08/2026"));
    }

    #[test]
    fn iso_datetime_rfc3339() {
        assert!(validate_iso_datetime("2026-08-18T14:32:00Z"));
        assert!(validate_iso_datetime("2026-08-18T14:32:00+02:00"));
        assert!(!validate_iso_datetime("2026-08-18 14:32"));
    }
}
