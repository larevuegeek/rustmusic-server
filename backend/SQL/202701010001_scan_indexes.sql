-- Les vues d'ensemble (accueil, albums, artistes, genres, versions) lisent toutes les pistes
-- d'une bibliothèque. Sans index couvrant, SQLite ouvrait chaque ligne, avec ses tags en JSON :
-- plusieurs secondes par requête sur 60 000 morceaux.
CREATE INDEX idx_lt_scan
    ON library_tracks(library_id, library_album_id, id, cache_id, file_id, artist_id,
                      duration, bitrate, sample_rate, play_count, last_played_at);
