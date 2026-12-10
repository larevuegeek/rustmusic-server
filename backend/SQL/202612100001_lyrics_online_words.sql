-- Mot à mot de LRCLIB pour des paroles lues dans les fichiers (tags, `.lrc`) qui n'en ont
-- pas (#70) : le texte et les lignes restent ceux du fichier, seuls les mots viennent de
-- LRCLIB. `online_words_checked_at` : cherché une fois (trouvé ou non), pas à chaque écoute.
ALTER TABLE lyrics ADD COLUMN online_words TEXT;
ALTER TABLE lyrics ADD COLUMN online_words_checked_at INTEGER;
