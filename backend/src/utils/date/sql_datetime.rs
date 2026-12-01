//! Dates telles que SQLite les écrit (`CURRENT_TIMESTAMP`) : UTC, sans fuseau.

use chrono::{DateTime, Utc};

/// Format de `CURRENT_TIMESTAMP`.
pub const SQL_DATETIME: &str = "%Y-%m-%d %H:%M:%S";

/// Une date UTC au format de `CURRENT_TIMESTAMP`, comparable en texte aux dates de la base.
pub fn sql_datetime(date: DateTime<Utc>) -> String {
    date.format(SQL_DATETIME).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn matches_sqlite_current_timestamp() {
        let date = Utc.with_ymd_and_hms(2026, 3, 9, 7, 5, 0).unwrap();
        assert_eq!(sql_datetime(date), "2026-03-09 07:05:00");
    }
}
