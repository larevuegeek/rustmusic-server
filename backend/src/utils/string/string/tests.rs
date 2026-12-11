use super::{search_fold, search_like};

#[test]
fn searches_ignore_the_kind_of_apostrophe() {
    assert_eq!(search_fold("D’Angelo"), search_fold("d'angelo"));
    assert_eq!(search_like(" D'Angelo "), "%d_angelo%");
    assert_eq!(search_like("Nirvana"), "%nirvana%");
}
