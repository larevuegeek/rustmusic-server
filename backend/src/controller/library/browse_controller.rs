//! Parcourir une bibliothèque : morceaux, albums, artistes, genres, années,
//! compositeurs, dossiers, mix et épingles (les vues de RustMusic 0.5).
//!
//! Toutes les routes sont sous `/api/libraries/{id}` : la bibliothèque est
//! vérifiée (profil actif), et chaque album, artiste ou morceau demandé doit
//! lui appartenir.

use axum::Json;
use axum::extract::{Path, Query, State};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;

use crate::service::library::{catalog, composer, folder_browse, genre_mix, library_pin, search_service};
use crate::service::playlist::sidebar_covers;
use crate::request::playlist::playback::PathsRequest;
use crate::request::library::library::{
    AlbumMixRequest, AlbumTracksRequest, AlbumsQuery, GenreQuery, GenresQuery, LimitQuery, MixQuery, NameQuery, PagingQuery, PathQuery, PlayedRequest, RatingRequest,
    SearchQuery, TracksQuery, YearsQuery,
};
use crate::security::guard::{ActiveProfil, ensure_album, ensure_artist, ensure_library, ensure_path, ensure_track};
use crate::utils::http::command_reply::{Reply, json, ok};

/// Taille de page par défaut des listes de morceaux.
const PAGE_SIZE: i64 = 200;

/// Rend n'importe quelle réponse de commande en JSON (les vues de la 0.5 ont
/// chacune leur type de ligne ; le client les lit telles quelles).
/// L'élément doit être dans la bibliothèque de la route.
fn same_library(found: i64, library_id: i64) -> AppResult<()> {
    if found != library_id {
        return Err(AppError::NotFound("Élément introuvable dans cette bibliothèque.".into()));
    }
    Ok(())
}

pub struct BrowseController;

#[karbon::controller(prefix = "/libraries")]
impl BrowseController {

    // ─── Recherche, sidebar, écoutes ───

    /// Recherche instantanée dans les bibliothèques du profil (Ctrl K).
    #[karbon::get("/search")]
    async fn search(State(state): State<AppState>, profil: ActiveProfil, Query(q): Query<SearchQuery>) -> Reply {
        json(search_service::search(state.db.pool(), q.q, q.limit, profil.id).await)
    }

    /// Découpage des noms de compositeurs (« Lennon/McCartney ») : séparateurs,
    /// noms parasites et règles par nom, pour que le client fasse les liens.
    #[karbon::get("/composer-split")]
    async fn composer_split(_profil: ActiveProfil) -> Reply {
        ok(composer::composer_split_config())
    }

    /// Pochettes des collections (bibliothèques, playlists) de la sidebar.
    #[karbon::get("/sidebar/covers")]
    async fn sidebar_covers(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(sidebar_covers::get_sidebar_covers(state.db.pool(), profil.id).await)
    }

    /// Où se trouvent des fichiers dans les bibliothèques (morceau, album, artiste) :
    /// les liens des écoutes récentes. Un chemin hors des bibliothèques du profil
    /// est simplement absent de la réponse.
    #[karbon::post("/locate")]
    async fn locate(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PathsRequest>) -> Reply {
        let locations = catalog::get_track_locations(state.db.pool(), payload.paths)
            .await
            .map_err(|e| AppError::internal(e, "Localisation des morceaux impossible"))?;

        let mut mine = Vec::with_capacity(locations.len());
        for location in locations {
            if ensure_library(&state, &profil, location.library_id).await.is_ok() {
                mine.push(location);
            }
        }

        ok(mine)
    }

    /// Un morceau écouté jusqu'au bout : compteur et date de dernière écoute.
    #[karbon::post("/played")]
    async fn played(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PlayedRequest>) -> Reply {
        ensure_path(&state, &profil, &payload.path).await?;
        json(catalog::mark_track_played(state.db.pool(), payload.path).await)
    }

    /// Tags complets d'un fichier de la bibliothèque.
    #[karbon::get("/file-tags")]
    async fn file_tags(State(state): State<AppState>, profil: ActiveProfil, Query(q): Query<PathQuery>) -> Reply {
        ensure_path(&state, &profil, &q.path).await?;
        let path = q.path;
        let tags = tokio::task::spawn_blocking(move || folder_browse::get_file_tags(path))
            .await
            .map_err(|e| AppError::internal(e, "Lecture des tags impossible"))?;
        json(tags)
    }

    /// Note d'un morceau de n'importe quelle bibliothèque du profil (favoris,
    /// playlists, récents mélangent les bibliothèques).
    #[karbon::put("/tracks/{track_id}/rating")]
    async fn rate_any(State(state): State<AppState>, profil: ActiveProfil, Path(track_id): Path<String>, Json(payload): Json<RatingRequest>) -> Reply {
        ensure_track(&state, &profil, &track_id).await?;
        json(catalog::set_track_rating(state.db.pool(), track_id, payload.rating).await)
    }

    // ─── Morceaux ───

    #[karbon::get("/{id}/tracks")]
    async fn tracks(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Query(q): Query<TracksQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(
            catalog::get_tracks_paginated(
                state.db.pool(),
                id,
                q.offset.max(0),
                q.limit.unwrap_or(PAGE_SIZE).clamp(1, 1000),
                &q,
            )
            .await,
        )
    }

    /// Position de chaque lettre dans la liste triée (navigation A–Z).
    #[karbon::get("/{id}/tracks/letters")]
    async fn track_letters(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Query(q): Query<TracksQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(
            catalog::get_track_letter_offsets(
                state.db.pool(), id, &q,
            )
            .await,
        )
    }

    /// Combinaisons des titres (genre, décennie, niveau, format, aimé, pochette) : le
    /// panneau Filtres de l'onglet Morceaux compte chaque choix sans charger la liste.
    #[karbon::get("/{id}/tracks/facets")]
    async fn track_facets(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Query(q): Query<TracksQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(catalog::get_track_combos(state.db.pool(), id, &q).await)
    }

    #[karbon::get("/{id}/tracks/{track_id}")]
    async fn track(State(state): State<AppState>, profil: ActiveProfil, Path((id, track_id)): Path<(i64, String)>) -> Reply {
        same_library(ensure_track(&state, &profil, &track_id).await?, id)?;
        json(catalog::get_track(state.db.pool(), track_id).await)
    }

    #[karbon::get("/{id}/tracks/{track_id}/artists")]
    async fn track_artists(State(state): State<AppState>, profil: ActiveProfil, Path((id, track_id)): Path<(i64, String)>) -> Reply {
        same_library(ensure_track(&state, &profil, &track_id).await?, id)?;
        json(catalog::get_track_artists(state.db.pool(), track_id).await)
    }

    /// Note d'un morceau : de 0,5 à 5 par demi-étoile, `null` efface.
    #[karbon::put("/{id}/tracks/{track_id}/rating")]
    async fn rate(State(state): State<AppState>, profil: ActiveProfil, Path((id, track_id)): Path<(i64, String)>, Json(payload): Json<RatingRequest>) -> Reply {
        same_library(ensure_track(&state, &profil, &track_id).await?, id)?;
        json(catalog::set_track_rating(state.db.pool(), track_id, payload.rating).await)
    }

    // ─── Albums ───

    #[karbon::get("/{id}/albums")]
    async fn albums(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Query(q): Query<AlbumsQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(catalog::get_albums(state.db.pool(), id, q.missing_cover).await)
    }

    #[karbon::get("/{id}/albums/{album_id}")]
    async fn album(State(state): State<AppState>, profil: ActiveProfil, Path((id, album_id)): Path<(i64, String)>) -> Reply {
        same_library(ensure_album(&state, &profil, &album_id).await?, id)?;
        json(catalog::get_album(state.db.pool(), album_id).await)
    }

    #[karbon::get("/{id}/albums/{album_id}/tracks")]
    async fn album_tracks(State(state): State<AppState>, profil: ActiveProfil, Path((id, album_id)): Path<(i64, String)>) -> Reply {
        same_library(ensure_album(&state, &profil, &album_id).await?, id)?;
        json(catalog::get_tracks_by_album(state.db.pool(), id, album_id).await)
    }

    // ─── Artistes ───

    #[karbon::get("/{id}/artists")]
    async fn artists(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(catalog::get_artists(state.db.pool(), id).await)
    }

    /// Titres de chaque artiste par genre, décennie, niveau et format (panneau Filtres).
    #[karbon::get("/{id}/artists/facets")]
    async fn artist_facets(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(catalog::get_artist_facets(state.db.pool(), id).await)
    }

    /// Fiche d'un artiste (artiste global ou lien de bibliothèque).
    #[karbon::get("/{id}/artists/{artist_id}")]
    async fn artist(State(state): State<AppState>, profil: ActiveProfil, Path((id, artist_id)): Path<(i64, String)>) -> Reply {
        ensure_artist(&state, &profil, &artist_id, id).await?;
        json(catalog::get_artist(state.db.pool(), artist_id).await)
    }

    /// Morceaux d'un artiste (identifiant d'artiste global, filtré sur la bibliothèque).
    #[karbon::get("/{id}/artist-tracks/{artist_id}")]
    async fn artist_tracks(State(state): State<AppState>, profil: ActiveProfil, Path((id, artist_id)): Path<(i64, String)>, Query(q): Query<PagingQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(catalog::get_tracks_by_artist_paginated(state.db.pool(), id, artist_id, q.limit, q.offset).await)
    }

    #[karbon::get("/{id}/artist-albums/{artist_id}")]
    async fn artist_albums(State(state): State<AppState>, profil: ActiveProfil, Path((id, artist_id)): Path<(i64, String)>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(catalog::get_albums_by_artist(state.db.pool(), id, artist_id).await)
    }

    #[karbon::get("/{id}/artist-similar/{artist_id}")]
    async fn similar_artists(State(state): State<AppState>, profil: ActiveProfil, Path((id, artist_id)): Path<(i64, String)>, Query(q): Query<LimitQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(catalog::get_similar_artists(state.db.pool(), id, artist_id, q.limit).await)
    }

    // ─── Genres, années, compositeurs ───

    /// Les genres ; `decades`, `tiers`, `formats` : compteurs, pochettes et artistes des
    /// seuls titres retenus.
    #[karbon::get("/{id}/genres")]
    async fn genres(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Query(q): Query<GenresQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        let filter = genre_mix::GenreFilter::parse(q.decades.as_deref(), q.tiers.as_deref(), q.formats.as_deref());
        json(genre_mix::get_genres(state.db.pool(), id, &filter).await)
    }

    #[karbon::get("/{id}/genre-tracks")]
    async fn genre_tracks(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Query(q): Query<GenreQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(genre_mix::get_tracks_by_genre(state.db.pool(), id, q.genre).await)
    }

    #[karbon::get("/{id}/year-tracks")]
    async fn year_tracks(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Query(q): Query<YearsQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(genre_mix::get_tracks_by_years(state.db.pool(), id, q.start, q.end).await)
    }

    #[karbon::get("/{id}/composers")]
    async fn composers(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(composer::get_composers(state.db.pool(), id).await)
    }

    #[karbon::get("/{id}/composer-tracks")]
    async fn composer_tracks(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Query(q): Query<NameQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(composer::get_tracks_by_composer(state.db.pool(), id, q.name).await)
    }

    // ─── Dossiers ───

    /// Explorateur : le contenu d'un dossier importé (jamais au-dessus).
    #[karbon::get("/{id}/folders")]
    async fn folders(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Query(q): Query<PathQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(folder_browse::list_directory(state.db.pool(), id, q.path).await)
    }

    #[karbon::get("/{id}/folder-tracks")]
    async fn folder_tracks(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Query(q): Query<PathQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(folder_browse::get_tracks_under_path(state.db.pool(), id, q.path).await)
    }

    // ─── Mix ───

    #[karbon::get("/{id}/mix-genres")]
    async fn mix_genres(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(genre_mix::get_mix_genres(state.db.pool(), id).await)
    }

    /// Un mix (du jour, d'un genre, d'une décennie, d'une année), varié en artistes.
    #[karbon::get("/{id}/mix")]
    async fn mix(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Query(q): Query<MixQuery>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(
            genre_mix::get_mix_tracks(
                state.db.pool(), id, q.kind, q.genre, q.decade, q.year, q.limit.unwrap_or(50).clamp(1, 500),
            )
            .await,
        )
    }

    /// Un mix pris dans une liste d'albums (un niveau de qualité, un de ses groupes).
    /// En POST : un niveau peut compter des milliers d'albums, trop pour une adresse.
    #[karbon::post("/{id}/mix/albums")]
    async fn mix_albums(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<AlbumMixRequest>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(genre_mix::get_album_mix_tracks(state.db.pool(), id, payload.albums, payload.limit.unwrap_or(100)).await)
    }

    /// Tous les titres d'une liste d'albums (fiche d'un niveau de qualité ou d'un de ses
    /// groupes). En POST, comme le mix : un niveau peut compter des milliers d'albums.
    #[karbon::post("/{id}/album-tracks")]
    async fn tracks_of_albums(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<AlbumTracksRequest>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(genre_mix::get_album_tracks(state.db.pool(), id, payload.albums).await)
    }

    // ─── Épingles ───

    #[karbon::get("/{id}/pins")]
    async fn pins(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(library_pin::get_library_pins(state.db.pool(), id).await)
    }

    #[karbon::post("/{id}/pins/albums/{album_id}")]
    async fn pin_album(State(state): State<AppState>, profil: ActiveProfil, Path((id, album_id)): Path<(i64, String)>) -> Reply {
        same_library(ensure_album(&state, &profil, &album_id).await?, id)?;
        json(library_pin::pin_album(state.db.pool(), id, album_id).await)
    }

    #[karbon::delete("/{id}/pins/albums/{album_id}")]
    async fn unpin_album(State(state): State<AppState>, profil: ActiveProfil, Path((id, album_id)): Path<(i64, String)>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(library_pin::unpin_album(state.db.pool(), id, album_id).await)
    }

    #[karbon::post("/{id}/pins/artists/{artist_id}")]
    async fn pin_artist(State(state): State<AppState>, profil: ActiveProfil, Path((id, artist_id)): Path<(i64, String)>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(library_pin::pin_artist(state.db.pool(), id, artist_id).await)
    }

    #[karbon::delete("/{id}/pins/artists/{artist_id}")]
    async fn unpin_artist(State(state): State<AppState>, profil: ActiveProfil, Path((id, artist_id)): Path<(i64, String)>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        json(library_pin::unpin_artist(state.db.pool(), id, artist_id).await)
    }
}
