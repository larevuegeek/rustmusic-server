-- Le favori d'une piste (`library_tracks.favorite`) suit les coups de cœur du profil
-- (`track_liked`, par chemin), que posent l'interface web, l'API Subsonic (`star`) et les
-- applications. La colonne n'était jamais écrite : l'attribut `starred` de l'API Subsonic, le
-- champ « Favori » des playlists intelligentes et le `favorite` des listes restaient faux.

-- Les coups de cœur déjà posés.
UPDATE library_tracks
SET favorite = EXISTS (
    SELECT 1
    FROM library_files lf
    JOIN library l ON l.id = library_tracks.library_id
    JOIN track_liked tl ON tl.profil_id = l.profil_id AND tl.path = lf.path
    WHERE lf.id = library_tracks.file_id
);

-- Un coup de cœur posé : les pistes de ce chemin dans les bibliothèques du profil.
CREATE TRIGGER trg_track_liked_insert
AFTER INSERT ON track_liked
FOR EACH ROW
BEGIN
  UPDATE library_tracks SET favorite = 1
  WHERE file_id IN (
    SELECT lf.id FROM library_files lf
    WHERE lf.path = NEW.path
      AND lf.library_id IN (SELECT id FROM library WHERE profil_id = NEW.profil_id)
  );
END;

-- Retiré.
CREATE TRIGGER trg_track_liked_delete
AFTER DELETE ON track_liked
FOR EACH ROW
BEGIN
  UPDATE library_tracks SET favorite = 0
  WHERE file_id IN (
    SELECT lf.id FROM library_files lf
    WHERE lf.path = OLD.path
      AND lf.library_id IN (SELECT id FROM library WHERE profil_id = OLD.profil_id)
  );
END;

-- Suivi d'un fichier déplacé ou renommé : l'ancien chemin perd le favori, le nouveau le prend.
CREATE TRIGGER trg_track_liked_path
AFTER UPDATE OF path, profil_id ON track_liked
FOR EACH ROW
BEGIN
  UPDATE library_tracks SET favorite = 0
  WHERE file_id IN (
    SELECT lf.id FROM library_files lf
    WHERE lf.path = OLD.path
      AND lf.library_id IN (SELECT id FROM library WHERE profil_id = OLD.profil_id)
  );
  UPDATE library_tracks SET favorite = 1
  WHERE file_id IN (
    SELECT lf.id FROM library_files lf
    WHERE lf.path = NEW.path
      AND lf.library_id IN (SELECT id FROM library WHERE profil_id = NEW.profil_id)
  );
END;

-- Une piste ajoutée (scan, rescan) sur un chemin déjà aimé : favorite d'emblée.
CREATE TRIGGER trg_library_tracks_favorite
AFTER INSERT ON library_tracks
FOR EACH ROW
BEGIN
  UPDATE library_tracks
  SET favorite = EXISTS (
    SELECT 1
    FROM library_files lf
    JOIN library l ON l.id = NEW.library_id
    JOIN track_liked tl ON tl.profil_id = l.profil_id AND tl.path = lf.path
    WHERE lf.id = NEW.file_id
  )
  WHERE id = NEW.id;
END;

-- Le chemin d'un fichier change (déplacement, renommage par l'atelier) : ses pistes suivent.
CREATE TRIGGER trg_library_files_path_favorite
AFTER UPDATE OF path ON library_files
FOR EACH ROW
BEGIN
  UPDATE library_tracks
  SET favorite = EXISTS (
    SELECT 1
    FROM library l
    JOIN track_liked tl ON tl.profil_id = l.profil_id AND tl.path = NEW.path
    WHERE l.id = library_tracks.library_id
  )
  WHERE file_id = NEW.id;
END;
