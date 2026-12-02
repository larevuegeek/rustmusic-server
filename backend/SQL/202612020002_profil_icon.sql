-- Avatar en icône d'un profil (« casque », « vinyle »…) : NULL, l'initiale du nom.
-- Une image envoyée (`avatar`) passe devant l'icône.
ALTER TABLE profil ADD COLUMN icon TEXT;
