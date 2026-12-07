-- Lyricsfile (YAML de LRCLIB) : paroles synchronisées mot à mot, gardées telles
-- quelles pour l'affichage et pour l'enregistrement à côté du fichier audio.
ALTER TABLE lyrics ADD COLUMN lyricsfile TEXT;

-- Paroles lues dans les fichiers : relues au prochain affichage, pour trouver un
-- `.lyricsfile.yaml` déjà posé à côté (par LRCGET, par exemple).
DELETE FROM lyrics WHERE source IN ('embedded', 'sidecar');
