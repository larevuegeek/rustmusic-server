//! L'allocateur de la glibc (Linux : NAS, Docker, paquets).
//!
//! Par défaut, la glibc ouvre une réserve de mémoire par thread actif (jusqu'à
//! 8 par cœur) et rend mal au système ce qui y a été libéré : après un scan ou
//! une navigation, le serveur gardait des dizaines de Mo inutilisés. Deux
//! réserves suffisent à un serveur dont le travail passe surtout par SQLite et
//! les entrées-sorties (mesuré : 86 → 31 Mo après la même navigation).

/// À appeler avant de démarrer le moindre thread (le runtime tokio).
/// `MALLOC_ARENA_MAX`, s'il est posé, reste maître : la glibc l'a déjà lu.
pub fn limit_allocator_arenas() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    if std::env::var_os("MALLOC_ARENA_MAX").is_none() {
        // SAFETY: mallopt ne fait que changer un réglage de l'allocateur ; appelé
        // avant tout autre thread, il ne court après aucune allocation concurrente.
        unsafe {
            libc::mallopt(libc::M_ARENA_MAX, 2);
        }
    }
}
