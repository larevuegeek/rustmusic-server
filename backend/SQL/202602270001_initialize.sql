-- ═══════════════════════════════════════════════════════════════════════════
--  RustMusic Server — schéma initial
-- ═══════════════════════════════════════════════════════════════════════════
--
--  # Écrit pour SQLite, pensé pour MySQL
--
--  SQLite est le moteur retenu : un démon auto-hébergé doit s'installer en
--  déposant un binaire sur un NAS, pas en montant un second service. Mais le
--  schéma évite tout ce qui interdirait un portage, parce que le jour où la
--  question se posera il sera trop tard pour y penser.
--
--  Six règles tenues partout dans ce fichier :
--
--  1. **Aucun identifiant auto-incrémenté.** `AUTOINCREMENT` (SQLite) et
--     `AUTO_INCREMENT` (MySQL) ne s'écrivent pas pareil et ne se comportent
--     pas pareil. Tous les identifiants sont des UUID `CHAR(36)` produits par
--     l'application. Bénéfice immédiat, sans rapport avec MySQL : ils sont
--     connus avant l'insertion et prévisibles en test.
--
--  2. **Aucune valeur par défaut calculée.** Pas de
--     `DEFAULT (lower(hex(randomblob(16))))` : c'est du SQLite pur, et c'est
--     ce qui rendait le schéma du client de bureau impossible à porter.
--     `DEFAULT CURRENT_TIMESTAMP` est en revanche commun aux deux.
--
--  3. **Toute colonne indexée est un `VARCHAR(n)`, jamais un `TEXT`.** MySQL
--     refuse d'indexer un `TEXT` sans longueur de préfixe, et plafonne une clé
--     d'index à 3072 octets — soit 768 caractères en utf8mb4.
--
--     La limite se calcule sur l'index **entier**, pas sur la colonne : un
--     index composé `(library_id, path)` additionne 36 et 768 caractères, donc
--     3216 octets, et MySQL le refuse. Les chemins indexés sont donc en
--     `VARCHAR(700)` : 36 + 700 font 2944 octets, avec de la marge.
--
--     Sept cents caractères pour un chemin de fichier musical, c'est déjà
--     extrême. Le scanner doit **rejeter** un chemin plus long avec un message
--     clair plutôt que de le tronquer en silence — un chemin tronqué est un
--     fichier perdu.
--
--     Les chemins non indexés — pochettes, vignettes, images d'artiste —
--     restent en `VARCHAR(768)`.
--
--  4. **Les index sont des instructions séparées**, sans `IF NOT EXISTS` :
--     MySQL ne connaît pas cette forme sur `CREATE INDEX`, et la syntaxe
--     `KEY ...` à l'intérieur d'un `CREATE TABLE` est refusée par SQLite.
--
--  5. **Aucun index partiel** (`CREATE UNIQUE INDEX … WHERE …`). MySQL ne les
--     a pas. Là où le client de bureau s'en servait — l'unicité de la
--     bibliothèque par défaut — l'information est portée par une colonne de
--     `users`, ce qui est de toute façon plus juste sur un serveur multi-compte.
--
--  6. **Aucun mot réservé en nom de colonne** : `key`, `order`, `rank`,
--     `groups`, `read`. D'où `setting_key` et `position`.
--
--  ## Ce qu'il resterait à faire pour MySQL
--
--  Une seule chose, mécanique : suffixer chaque `CREATE TABLE` par
--  `ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci`.
--  Et activer les clés étrangères — InnoDB les applique d'office, SQLite
--  exige `PRAGMA foreign_keys = ON` à chaque connexion.
--
--  ## Ce que ce schéma ne reprend pas du client de bureau
--
--  Il n'y a pas de table de cache d'analyse indexée par chemin. Sur le poste
--  de travail, elle évitait de réanalyser un fichier déjà vu ; ici l'analyse
--  vit directement dans `tracks`, dont `files` porte la date de modification.
--  Une table de moins, et plus de chemin dupliqué entre deux tables.
--
--  Et les statistiques d'écoute sont **par utilisateur** : c'est la différence
--  de fond entre un lecteur et un serveur. Compteur, note et favori ne sont
--  pas des propriétés du morceau, mais de la relation entre un compte et lui.
-- ═══════════════════════════════════════════════════════════════════════════


-- ───────────────────────────────────────────────────────────────────────────
--  COMPTES ET SÉCURITÉ
-- ───────────────────────────────────────────────────────────────────────────
--
--  Structure reprise du CRM `domainedesnoms`, portée aux règles ci-dessus.
--  Quatre différences, toutes imposées par la portabilité :
--
--  - Pas de `BIGINT AUTO_INCREMENT` doublé d'un `uuid` : un seul `CHAR(36)`.
--    Le couple identifiant technique / identifiant public est un héritage des
--    ORM PHP ; ici l'UUID suffit et ne fuit rien de plus.
--  - Pas d'`ENUM` : c'est du MySQL pur, SQLite ne l'a pas. Les valeurs
--    admises sont dans le commentaire, et c'est l'application qui les tient.
--  - Pas d'`ON UPDATE CURRENT_TIMESTAMP` : MySQL seul le connaît. C'est donc
--    au code de poser `updated_at`.
--  - Index déclarés à part, jamais dans le `CREATE TABLE`.
--
--  # Ce qui est prévu mais pas encore branché
--  Double authentification par application (TOTP) et par courriel, codes de
--  récupération, réinitialisation de mot de passe, verrouillage après échecs,
--  limitation de débit, historique de connexion, journal d'audit. Les tables
--  existent pour que ces fonctions s'ajoutent sans migration ni reprise de
--  données — pas parce qu'elles sont implémentées.
--
--  Trois règles s'y répètent, et elles ne sont pas négociables :
--  **rien de secret n'est stocké en clair** — jeton, code de récupération, code
--  à usage unique sont hachés ; **tout code est à usage unique**, marqué
--  consommé avant même d'être validé ; et **le hachage rapide suffit pour un
--  secret tiré au hasard** — SHA-256 pour les codes, Argon2id pour les seuls
--  mots de passe, qui eux sont choisis par un humain.

-- Un compte du serveur.
--
-- Le mot de passe n'est jamais stocké : seule son empreinte l'est, produite
-- par un algorithme lent et salé — Argon2id. La colonne est large parce qu'une
-- empreinte au format PHC encode ses paramètres avec elle, et qu'ils
-- augmenteront avec le temps.
CREATE TABLE IF NOT EXISTS users (
    id                  CHAR(36)      NOT NULL,
    username            VARCHAR(64)   NOT NULL,
    email               VARCHAR(255),
    -- Format PHC complet : $argon2id$v=19$m=…,t=…,p=…$sel$empreinte
    password_hash       VARCHAR(255)  NOT NULL,
    display_name        VARCHAR(128),
    avatar_path         VARCHAR(768),

    is_active           TINYINT       NOT NULL DEFAULT 1,
    -- Compte créé par un administrateur : le mot de passe provisoire doit être
    -- changé à la première connexion.
    must_change_password TINYINT      NOT NULL DEFAULT 0,

    -- ─── Défense contre la force brute ───
    -- Un serveur exposé sur le web se fait tester en permanence. Le compteur
    -- et la date de déverrouillage vivent sur le compte, pas en mémoire : un
    -- redémarrage du démon ne doit pas offrir un nouveau quota d'essais.
    failed_login_count  INT           NOT NULL DEFAULT 0,
    locked_until        DATETIME,

    -- Bibliothèque et profil ouverts à la connexion. Des colonnes plutôt que
    -- des index partiels, que MySQL n'a pas.
    default_library_id  CHAR(36),
    default_profile_id  CHAR(36),

    last_login_at       DATETIME,
    last_login_ip       VARCHAR(45),
    created_at          DATETIME      NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at          DATETIME      NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id)
);

CREATE UNIQUE INDEX idx_users_username ON users(username);
CREATE UNIQUE INDEX idx_users_email ON users(email);


-- Les rôles, en table et non en colonne.
--
-- Une colonne `role` sur le compte suffit tant qu'il y en a deux. Elle cesse
-- de suffire au premier « lecture seule sauf sur sa propre bibliothèque », et
-- la migration se fait alors sur des comptes en production. La table coûte
-- deux jointures et rend ce moment indolore.
CREATE TABLE IF NOT EXISTS roles (
    id          CHAR(36)      NOT NULL,
    -- Identifiant technique, stable : c'est lui que le code teste.
    code        VARCHAR(50)   NOT NULL,
    label       VARCHAR(100)  NOT NULL,
    description VARCHAR(255),
    PRIMARY KEY (id)
);

CREATE UNIQUE INDEX idx_roles_code ON roles(code);


CREATE TABLE IF NOT EXISTS user_roles (
    user_id CHAR(36) NOT NULL,
    role_id CHAR(36) NOT NULL,
    granted_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, role_id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (role_id) REFERENCES roles(id) ON DELETE CASCADE
);

CREATE INDEX idx_user_roles_role ON user_roles(role_id);


-- Une session ouverte sur un appareil.
--
-- Séparée du compte parce qu'un même utilisateur en ouvre plusieurs — le
-- navigateur, le téléphone, l'application de bureau, un client Subsonic — et
-- qu'il doit pouvoir en révoquer une sans déconnecter les autres.
--
-- Le jeton n'est **pas** stocké en clair : une lecture de la base suffirait à
-- usurper la session. On garde son empreinte et on compare.
--
-- Le détail de l'appareil n'est pas cosmétique : c'est ce qui permet à
-- l'utilisateur de reconnaître une session qu'il n'a pas ouverte.
CREATE TABLE IF NOT EXISTS user_device_sessions (
    id            CHAR(36)      NOT NULL,
    user_id       CHAR(36)      NOT NULL,
    token_hash    VARCHAR(128)  NOT NULL,
    -- 'web' | 'desktop' | 'mobile' | 'subsonic' | 'dlna'
    client_type   VARCHAR(24),
    client_name   VARCHAR(128),
    user_agent    VARCHAR(500),
    browser       VARCHAR(100),
    os            VARCHAR(100),
    device_type   VARCHAR(20),
    device_name   VARCHAR(100),
    ip_address    VARCHAR(45),
    -- Session issue d'une authentification à deux facteurs complète. Une
    -- session ouverte avant la vérification du second facteur ne doit pas
    -- donner les mêmes droits.
    is_trusted    TINYINT       NOT NULL DEFAULT 0,
    revoked_at    DATETIME,
    last_used_at  DATETIME,
    expires_at    DATETIME      NOT NULL,
    created_at    DATETIME      NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX idx_sessions_token ON user_device_sessions(token_hash);
CREATE INDEX idx_sessions_user ON user_device_sessions(user_id);
CREATE INDEX idx_sessions_expires ON user_device_sessions(expires_at);


-- Double authentification par code temporaire (TOTP).
--
-- Table à part et non colonnes sur le compte : le secret est une donnée d'un
-- tout autre niveau de sensibilité que le nom d'affichage, et le sortir de la
-- table principale évite qu'un `SELECT *` distrait le fasse voyager.
--
-- **Prévu, pas branché.** Rien ne lit cette table aujourd'hui.
CREATE TABLE IF NOT EXISTS user_two_factor (
    user_id      CHAR(36)      NOT NULL,
    -- Secret partagé, en base32. À chiffrer au repos le jour où c'est activé :
    -- en clair, il vaut le mot de passe.
    secret       VARCHAR(128)  NOT NULL,
    is_enabled   TINYINT       NOT NULL DEFAULT 0,
    -- Renseigné quand l'utilisateur a prouvé que son application génère bien
    -- les mêmes codes. Avant, on n'exige pas le second facteur — sinon une
    -- configuration ratée enferme le compte dehors.
    verified_at  DATETIME,
    created_at   DATETIME      NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);


-- Codes de récupération TOTP.
--
-- # Pourquoi une table et non une colonne
-- Les entasser dans un `TEXT` séparé par des virgules oblige à relire, découper
-- et réécrire toute la chaîne pour marquer un seul code comme consommé — et
-- deux connexions simultanées se marchent dessus. Une ligne par code rend
-- l'usage unique atomique, et l'index dit en une requête combien il en reste.
--
-- # Ce que ça évite
-- Sans codes de récupération, perdre son téléphone veut dire perdre son compte,
-- et donc passer par le support — c'est-à-dire ouvrir une surface d'ingénierie
-- sociale. Dix codes sont générés à l'activation, montrés **une seule fois**,
-- puis stockés hachés.
--
-- # SHA-256 et non Argon2
-- Contrairement à un mot de passe, un code de récupération est tiré au hasard :
-- une cinquantaine de bits d'entropie rendent la recherche exhaustive et les
-- tables arc-en-ciel sans objet. Et la vérification parcourt les codes restants
-- à chaque tentative — un hachage lent y coûterait cher pour rien.
--
-- **Prévu, pas branché.**
CREATE TABLE IF NOT EXISTS user_totp_recovery (
    id         CHAR(36)  NOT NULL,
    user_id    CHAR(36)  NOT NULL,
    -- SHA-256 hexadécimal du code normalisé.
    code_hash  CHAR(64)  NOT NULL,
    -- NULL : disponible. Renseigné : consommé, et définitivement.
    used_at    DATETIME,
    created_at DATETIME  NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX idx_totp_recovery_unique ON user_totp_recovery(user_id, code_hash);
CREATE INDEX idx_totp_recovery_unused ON user_totp_recovery(user_id, used_at);


-- Codes à usage unique envoyés par courriel.
--
-- Second canal, pour qui ne veut pas d'application d'authentification — et
-- filet quand le téléphone est resté à la maison.
--
-- # Le code est haché, comme le reste
-- Le stocker en clair mettrait un code exploitable dans chaque sauvegarde de
-- base, pendant toute sa fenêtre de validité. Pour un attaquant qui a déjà le
-- mot de passe, c'est la connexion offerte. SHA-256 suffit ici aussi : la
-- protection contre la recherche exhaustive vient de l'usage unique et de la
-- limitation de débit, pas de la lenteur du hachage.
--
-- **Prévu, pas branché.**
CREATE TABLE IF NOT EXISTS user_two_factor_codes (
    id          CHAR(36)     NOT NULL,
    user_id     CHAR(36)     NOT NULL,
    -- 'email' | 'sms'
    channel     VARCHAR(16)  NOT NULL DEFAULT 'email',
    -- SHA-256 hexadécimal du code à six chiffres.
    code_hash   CHAR(64)     NOT NULL,
    -- Consommé : le rejeu est impossible même dans la fenêtre de validité.
    used_at     DATETIME,
    -- Nombre de vérifications ratées sur ce code : au-delà de trois, on
    -- l'invalide plutôt que d'attendre son expiration.
    attempts    INT          NOT NULL DEFAULT 0,
    expires_at  DATETIME     NOT NULL,
    created_at  DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE INDEX idx_2fa_codes_user ON user_two_factor_codes(user_id, expires_at);


-- Jeton à usage unique : réinitialisation de mot de passe, invitation.
--
-- Comme pour les sessions, seule l'empreinte est stockée. `used_at` interdit
-- le rejeu : un lien de réinitialisation retrouvé dans une boîte mail six mois
-- plus tard ne doit pas rouvrir le compte.
--
-- **Prévu, pas branché.**
CREATE TABLE IF NOT EXISTS user_tokens (
    id         CHAR(36)      NOT NULL,
    user_id    CHAR(36)      NOT NULL,
    -- 'password_reset' | 'invitation' | 'email_verification'
    token_type VARCHAR(32)   NOT NULL,
    token_hash VARCHAR(128)  NOT NULL,
    expires_at DATETIME      NOT NULL,
    used_at    DATETIME,
    created_at DATETIME      NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX idx_user_tokens_hash ON user_tokens(token_hash);
CREATE INDEX idx_user_tokens_user ON user_tokens(user_id, token_type);


-- Historique des connexions, réussies et manquées.
--
-- Les échecs comptent autant que les réussites : c'est en les regardant qu'on
-- voit une attaque, et c'est ce qu'on montre à l'utilisateur pour qu'il
-- reconnaisse une tentative qui n'est pas la sienne.
--
-- La ligne est conservée même si le compte est supprimé ? Non — la cascade
-- l'emporte. Un serveur familial n'a pas de contrainte de conservation, et
-- garder l'historique d'un compte effacé serait le contraire de ce qu'on
-- promet en le supprimant.
--
-- **Prévu, pas branché.**
CREATE TABLE IF NOT EXISTS user_login_history (
    id             CHAR(36)      NOT NULL,
    user_id        CHAR(36),
    -- Conservé tel quel même si le compte n'existe pas : une tentative sur un
    -- nom inconnu est justement ce qu'on veut voir.
    attempted_name VARCHAR(64),
    -- 'success' | 'failed' | 'blocked' | 'two_factor_required'
    status         VARCHAR(24)   NOT NULL DEFAULT 'success',
    failure_reason VARCHAR(255),
    ip_address     VARCHAR(45),
    user_agent     VARCHAR(500),
    browser        VARCHAR(100),
    os             VARCHAR(100),
    country        VARCHAR(100),
    city           VARCHAR(100),
    created_at     DATETIME      NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE INDEX idx_login_history_user ON user_login_history(user_id, created_at);
CREATE INDEX idx_login_history_date ON user_login_history(created_at);
CREATE INDEX idx_login_history_ip ON user_login_history(ip_address, created_at);


-- Les réglages du compte.
--
-- Réduits à ce qui ne dépend pas de l'auditeur : la sécurité et ce qui est
-- notifié à son propriétaire. Tout le reste — apparence, langue, qualité
-- d'écoute — vit sur le profil, parce qu'un enfant et son parent ne partagent
-- ni l'un ni l'autre.
CREATE TABLE IF NOT EXISTS user_preferences (
    user_id           CHAR(36)  NOT NULL,
    -- Une connexion depuis un appareil inconnu : c'est le signal qui compte.
    notify_new_login  TINYINT   NOT NULL DEFAULT 1,
    notify_scan_done  TINYINT   NOT NULL DEFAULT 0,
    updated_at        DATETIME  NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);


-- Qui a accès à quelle bibliothèque.
--
-- Table de liaison plutôt qu'une colonne : un compte peut voir plusieurs
-- bibliothèques, et une bibliothèque être partagée à plusieurs comptes. C'est
-- le cas d'usage familial, et il arrive tout de suite.
CREATE TABLE IF NOT EXISTS user_libraries (
    user_id     CHAR(36)    NOT NULL,
    library_id  CHAR(36)    NOT NULL,
    -- 'read' | 'write'. « write » autorisera la correction des tags depuis le
    -- client web ; rien ne le lit encore.
    permission  VARCHAR(16) NOT NULL DEFAULT 'read',
    created_at  DATETIME    NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, library_id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE INDEX idx_user_libraries_library ON user_libraries(library_id);

-- =========================
-- artists
-- =========================
DROP TABLE IF EXISTS "artists";
CREATE TABLE artists (
  id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
  name TEXT NOT NULL,
  name_normalized TEXT NOT NULL,
  sort_name TEXT NOT NULL,
  bio TEXT,
  image_url TEXT,
  musicbrainz_id TEXT UNIQUE,
  country TEXT,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

DROP INDEX IF EXISTS "idx_artists_name_normalized";
CREATE UNIQUE INDEX idx_artists_name_normalized
ON artists(name_normalized);

DROP INDEX IF EXISTS "idx_artists_musicbrainz";
CREATE INDEX idx_artists_musicbrainz ON artists(musicbrainz_id);

-- =========================
-- library
-- =========================
DROP TABLE IF EXISTS "library";
CREATE TABLE library (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profil_id INTEGER NOT NULL,
    name TEXT NOT NULL,
    description TEXT NULL,
    cover TEXT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    total_tracks INTEGER NOT NULL DEFAULT 0,
    total_albums INTEGER NOT NULL DEFAULT 0,
    total_artists INTEGER NOT NULL DEFAULT 0,
    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at DATETIME NULL,
    FOREIGN KEY (profil_id) REFERENCES profil(id)
        ON DELETE CASCADE
        ON UPDATE CASCADE
);

DROP INDEX IF EXISTS "idx_library_position";
CREATE INDEX idx_library_position ON library(position);

DROP INDEX IF EXISTS "idx_library_profil_id";
CREATE INDEX idx_library_profil_id ON library(profil_id);

DROP INDEX IF EXISTS "uniq_library_name_per_profil";
CREATE UNIQUE INDEX uniq_library_name_per_profil
ON library(profil_id, name);

-- =========================
-- library_albums
-- =========================
DROP TABLE IF EXISTS "library_albums";
CREATE TABLE library_albums (
  id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
  library_id INTEGER NOT NULL,
  artist_id TEXT NOT NULL,
  title TEXT NOT NULL,
  title_normalized TEXT NOT NULL,
  year INTEGER,
  genre TEXT,
  cover_url TEXT,
  musicbrainz_id TEXT UNIQUE,
  album_type TEXT DEFAULT 'album',
  total_tracks INTEGER DEFAULT 0,
  total_duration REAL DEFAULT 0,
  notes TEXT,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (library_id) REFERENCES library(id) ON DELETE CASCADE,
  FOREIGN KEY (artist_id) REFERENCES artists(id) ON DELETE SET NULL,
  UNIQUE (library_id, artist_id, title_normalized)
);

DROP INDEX IF EXISTS "idx_library_albums_artist";
CREATE INDEX idx_library_albums_artist ON library_albums(artist_id);

DROP INDEX IF EXISTS "idx_library_albums_library";
CREATE INDEX idx_library_albums_library ON library_albums(library_id);

DROP INDEX IF EXISTS "idx_library_albums_year";
CREATE INDEX idx_library_albums_year ON library_albums(year);

DROP INDEX IF EXISTS "idx_library_albums_library_title";
CREATE INDEX idx_library_albums_library_title ON library_albums(library_id, title_normalized);

-- =========================
-- library_albums_artists
-- =========================
DROP TABLE IF EXISTS library_album_artists;

CREATE TABLE library_album_artists (
  id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
  library_id INTEGER NOT NULL,
  library_album_id TEXT NOT NULL,
  artist_id TEXT NOT NULL,
  role TEXT DEFAULT 'primary', -- primary | featured | composer | etc

  FOREIGN KEY (library_album_id) REFERENCES library_albums(id) ON DELETE CASCADE,
  FOREIGN KEY (artist_id) REFERENCES artists(id) ON DELETE CASCADE,

  UNIQUE(library_album_id, artist_id)
);

DROP INDEX IF EXISTS "idx_laa_library_artist_album";
CREATE INDEX idx_laa_library_artist_album
ON library_album_artists(library_id, artist_id, library_album_id);

DROP INDEX IF EXISTS "idx_laa_album_id";
CREATE INDEX idx_laa_album_id
ON library_album_artists(library_album_id);

-- =========================
-- library_artists
-- =========================
DROP TABLE IF EXISTS "library_artists";
CREATE TABLE library_artists (
  id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
  library_id INTEGER NOT NULL,
  artist_id INTEGER NOT NULL,
  total_albums INTEGER DEFAULT 0,
  total_tracks INTEGER DEFAULT 0,
  total_duration REAL DEFAULT 0,
  custom_image_url TEXT,
  notes TEXT,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (library_id) REFERENCES library(id) ON DELETE CASCADE,
  FOREIGN KEY (artist_id) REFERENCES artists(id) ON DELETE CASCADE,
  UNIQUE(library_id, artist_id)
);

DROP INDEX IF EXISTS "idx_library_artists_artist";
CREATE INDEX idx_library_artists_artist ON library_artists(artist_id);

DROP INDEX IF EXISTS "idx_library_artists_created_at";
CREATE INDEX idx_library_artists_created_at ON library_artists(created_at);

DROP INDEX IF EXISTS "idx_library_artists_library";
CREATE INDEX idx_library_artists_library ON library_artists(library_id);

-- =========================
-- library_cache
-- =========================
DROP TABLE IF EXISTS "library_cache";
CREATE TABLE library_cache (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    path TEXT NOT NULL UNIQUE,
    title TEXT,
    artist TEXT,
    album TEXT,
    album_artist TEXT,
    year TEXT,
    genre TEXT,
    track_number INTEGER,
    disc_number INTEGER,
    duration REAL,
    bitrate INTEGER,
    bits_per_sample INTEGER,
    sample_rate INTEGER,
    channels INTEGER,
    audio_format TEXT,
    mime_type TEXT,
    file_size INTEGER,
    extra_tags TEXT,
    thumbnail_path TEXT,
    last_scanned_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

DROP INDEX IF EXISTS "idx_library_title";
CREATE INDEX idx_library_title ON library_cache(title);

DROP INDEX IF EXISTS "idx_library_artist";
CREATE INDEX idx_library_artist ON library_cache(artist);

DROP INDEX IF EXISTS "idx_library_album";
CREATE INDEX idx_library_album ON library_cache(album);

-- =========================
-- library_dirs
-- =========================
DROP TABLE IF EXISTS "library_dirs";
CREATE TABLE library_dirs (
  id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
  library_id INTEGER NOT NULL,
  path TEXT NOT NULL,
  name TEXT NOT NULL,
  is_recursive BOOLEAN DEFAULT 1,
  is_active BOOLEAN DEFAULT 1,
  watch_enabled BOOLEAN DEFAULT 1,
  include_patterns TEXT,
  exclude_patterns TEXT,
  total_files INTEGER DEFAULT 0,
  total_size INTEGER DEFAULT 0,
  last_scan_at DATETIME,
  scan_status TEXT DEFAULT 'pending',
  scan_error TEXT,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (library_id) REFERENCES library(id) ON DELETE CASCADE,
  UNIQUE(library_id, path)
);

DROP INDEX IF EXISTS "idx_library_dirs_active";
CREATE INDEX idx_library_dirs_active ON library_dirs(library_id, is_active);

DROP INDEX IF EXISTS "idx_library_dirs_library";
CREATE INDEX idx_library_dirs_library ON library_dirs(library_id);

-- =========================
-- library_files
-- =========================
DROP TABLE IF EXISTS "library_files";
CREATE TABLE library_files (
  id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
  library_id INTEGER NOT NULL,
  library_dir_id TEXT,
  cache_id INTEGER,
  path TEXT NOT NULL,
  filename TEXT NOT NULL,
  extension TEXT,
  size INTEGER,
  file_hash TEXT,
  modified_at DATETIME,
  status TEXT DEFAULT 'pending',
  is_available BOOLEAN DEFAULT 1,
  error_message TEXT,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  last_verified_at DATETIME,
  FOREIGN KEY (library_id) REFERENCES library(id) ON DELETE CASCADE,
  FOREIGN KEY (library_dir_id) REFERENCES library_dirs(id) ON DELETE CASCADE,
  FOREIGN KEY (cache_id) REFERENCES library_cache(id) ON DELETE SET NULL,
  UNIQUE (library_id, path)
);

DROP INDEX IF EXISTS "idx_library_files_hash";
CREATE INDEX idx_library_files_hash ON library_files(file_hash);

DROP INDEX IF EXISTS "idx_library_files_library";
CREATE INDEX idx_library_files_library ON library_files(library_id);

DROP INDEX IF EXISTS "idx_library_files_parent";
CREATE INDEX idx_library_files_parent ON library_files(library_dir_id);

DROP INDEX IF EXISTS "idx_library_files_status";
CREATE INDEX idx_library_files_status ON library_files(library_id, status);

-- =========================
-- library_tracks
-- =========================
DROP TABLE IF EXISTS "library_tracks";
CREATE TABLE library_tracks (
  id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
  library_id INTEGER NOT NULL,
  file_id TEXT NOT NULL,
  cache_id INTEGER,
  artist_id TEXT,
  library_album_id TEXT,
  title TEXT NOT NULL,
  title_normalized TEXT NOT NULL,
  track_number INTEGER,
  disc_number INTEGER DEFAULT 1,
  tags TEXT,
  duration REAL,
  bitrate INTEGER,
  sample_rate INTEGER,
  play_count INTEGER DEFAULT 0,
  last_played_at DATETIME,
  rating INTEGER,
  favorite BOOLEAN DEFAULT 0,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (library_id) REFERENCES library(id) ON DELETE CASCADE,
  FOREIGN KEY (file_id) REFERENCES library_files(id) ON DELETE CASCADE,
  FOREIGN KEY (cache_id) REFERENCES library_cache(id) ON DELETE SET NULL,
  FOREIGN KEY (artist_id) REFERENCES artists(id) ON DELETE SET NULL,
  FOREIGN KEY (library_album_id) REFERENCES library_albums(id) ON DELETE SET NULL,
  UNIQUE (library_id, file_id)
);

DROP INDEX IF EXISTS "idx_library_tracks_album";
CREATE INDEX idx_library_tracks_album ON library_tracks(library_album_id);

DROP INDEX IF EXISTS "idx_library_tracks_artist";
CREATE INDEX idx_library_tracks_artist ON library_tracks(artist_id);

DROP INDEX IF EXISTS "idx_library_tracks_library";
CREATE INDEX idx_library_tracks_library ON library_tracks(library_id);

DROP INDEX IF EXISTS "idx_library_tracks_played";
CREATE INDEX idx_library_tracks_played ON library_tracks(last_played_at);

DROP INDEX IF EXISTS "idx_library_tracks_title";
CREATE INDEX idx_library_tracks_title ON library_tracks(title_normalized);


-- =========================
-- library_tracks_artists
-- =========================
CREATE TABLE library_track_artists (
    id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),

    library_id INTEGER NOT NULL,
    library_track_id TEXT NOT NULL,
    artist_id TEXT NOT NULL,

    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,

    FOREIGN KEY (library_id) REFERENCES library(id) ON DELETE CASCADE,
    FOREIGN KEY (library_track_id) REFERENCES library_tracks(id) ON DELETE CASCADE,
    FOREIGN KEY (artist_id) REFERENCES artists(id) ON DELETE CASCADE,

    -- Empêche les doublons track ↔ artist
    UNIQUE (library_track_id, artist_id)
);

CREATE INDEX idx_lta_track_id
ON library_track_artists (library_track_id);

CREATE INDEX idx_lta_artist_id
ON library_track_artists (artist_id);

CREATE INDEX idx_lta_library_id
ON library_track_artists (library_id);

CREATE INDEX idx_lta_library_track
ON library_track_artists (library_id, library_track_id);

-- =========================
-- playlist
-- =========================
DROP TABLE IF EXISTS "playlists";
CREATE TABLE playlists (
    id INTEGER PRIMARY KEY AUTOINCREMENT,

    -- relations
    profil_id INTEGER NOT NULL,
    library_id INTEGER NULL, -- optionnel (playlist dans une library)

    -- données
    name TEXT NOT NULL,
    description TEXT NULL,

    -- apparence
    color TEXT NOT NULL DEFAULT '#8b5cf6',
    icon TEXT NOT NULL DEFAULT 'mynaui:music',
    cover TEXT NULL,

    -- stats simples
    track_count INTEGER NOT NULL DEFAULT 0,
    duration INTEGER NOT NULL DEFAULT 0, -- en secondes

    -- ordre / tri
    position INTEGER NOT NULL DEFAULT 0,

    -- timestamps
    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at DATETIME NULL,

    FOREIGN KEY (profil_id) REFERENCES profil(id)
        ON DELETE CASCADE
        ON UPDATE CASCADE,

    FOREIGN KEY (library_id) REFERENCES library(id)
        ON DELETE SET NULL
        ON UPDATE CASCADE
);

-- =========================
-- playlist_items
-- =========================
DROP TABLE IF EXISTS "playlist_items";
CREATE TABLE playlist_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,

    playlist_id INTEGER NOT NULL,
    library_track_id TEXT NOT NULL,

    sort_index INTEGER NOT NULL DEFAULT 0,

    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,

    FOREIGN KEY (playlist_id) REFERENCES playlists(id)
        ON DELETE CASCADE,

    FOREIGN KEY (library_track_id) REFERENCES library_tracks(id)
        ON DELETE CASCADE,

    UNIQUE (playlist_id, library_track_id)
);

DROP INDEX IF EXISTS "idx_playlist_items_playlist";
CREATE INDEX idx_playlist_items_playlist
    ON playlist_items(playlist_id);

DROP INDEX IF EXISTS "idx_playlist_items_sort";
CREATE INDEX idx_playlist_items_sort
    ON playlist_items(playlist_id, sort_index);


-- =========================
-- profil
-- =========================
DROP TABLE IF EXISTS "profil";
CREATE TABLE profil (
    id INTEGER PRIMARY KEY AUTOINCREMENT,

    -- compte propriétaire. NULL tant que l'installation n'a pas eu lieu :
    -- le profil Default naît avant le premier compte, et l'assistant
    -- d'installation le rattache à l'admin en le renommant.
    user_id CHAR(36) NULL,

    -- identité
    name TEXT NOT NULL,
    avatar TEXT NULL,
    color TEXT NOT NULL DEFAULT '#22c55e',

    -- infos complémentaires
    bio TEXT NULL,
    is_active INTEGER NOT NULL DEFAULT 1, -- 0 / 1
    role TEXT NOT NULL DEFAULT 'user',     -- user | admin | guest

    -- timestamps
    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at DATETIME NULL,

    -- SET NULL et non CASCADE : supprimer un compte ne doit pas emporter
    -- ses profils (le trigger interdit de toute façon de supprimer le
    -- profil 1) — ils redeviennent orphelins, réattribuables.
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE SET NULL
);

DROP INDEX IF EXISTS "idx_profil_user";
CREATE INDEX idx_profil_user ON profil(user_id);

DROP INDEX IF EXISTS "idx_profil_active";
CREATE INDEX idx_profil_active ON profil(is_active);

DROP INDEX IF EXISTS "idx_profil_name";
CREATE INDEX idx_profil_name ON profil(name);

-- INSERT PROFIL PAR DEFAULT
INSERT INTO profil (id, name, role, is_active)
VALUES (1, 'Default', 'admin', 1);

-- =========================
-- Queue
-- =========================
CREATE TABLE IF NOT EXISTS queue_state (
    profil_id INTEGER PRIMARY KEY,
    current_index INTEGER NOT NULL DEFAULT -1,
    is_shuffled BOOLEAN NOT NULL DEFAULT 0,
    repeat_mode TEXT NOT NULL DEFAULT 'off',
    FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE
);

-- On initialise la ligne par défaut
INSERT OR IGNORE INTO queue_state (profil_id, current_index, is_shuffled, repeat_mode) 
VALUES (1, -1, 0, 'off');

-- 2. Table des pistes
CREATE TABLE IF NOT EXISTS queue_tracks (
    queue_id TEXT PRIMARY KEY,
    profil_id INTEGER NOT NULL DEFAULT 1,
    position INTEGER NOT NULL,
    path TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT,
    duration REAL,
    cover TEXT,
    FOREIGN KEY (profil_id) REFERENCES queue_state(profil_id) ON DELETE CASCADE
);

-- 3. L'index optimisé pour charger la file ultra vite
CREATE INDEX IF NOT EXISTS idx_queue_tracks_profil_position 
ON queue_tracks(profil_id, position);
-- =========================
-- recent_files
-- =========================
DROP TABLE IF EXISTS "recent_files";
CREATE TABLE recent_files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    library_id INTEGER NOT NULL,
    path TEXT NOT NULL UNIQUE,
    last_played_at DATETIME NOT NULL,
    last_position REAL DEFAULT 0,
    play_count INTEGER DEFAULT 1,

    FOREIGN KEY(library_id) REFERENCES library_cache(id)
        ON DELETE CASCADE
);

DROP INDEX IF EXISTS "idx_recent_files_last_played";
CREATE INDEX idx_recent_files_last_played
    ON recent_files(last_played_at DESC);

DROP INDEX IF EXISTS "idx_recent_files_library";
CREATE INDEX idx_recent_files_library
    ON recent_files(library_id);

DROP INDEX IF EXISTS "idx_recent_files_path";
CREATE INDEX idx_recent_files_path
    ON recent_files(path);

-- =========================
-- settings
-- =========================
DROP TABLE IF EXISTS "settings";
CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT
);

-- =========================
-- track_liked
-- =========================
DROP TABLE IF EXISTS "track_liked";
CREATE TABLE track_liked (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  profil_id INTEGER NOT NULL,
  library_cache_id INTEGER,
  path TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE,
  FOREIGN KEY (library_cache_id) REFERENCES library_cache(id) ON DELETE SET NULL,

  UNIQUE(profil_id, path)
);


-- =========================
-- TRIGGERS
-- =========================
DROP TRIGGER IF EXISTS "prevent_delete_admin_profil";
CREATE TRIGGER prevent_delete_admin_profil
BEFORE DELETE ON profil
FOR EACH ROW
WHEN OLD.id = 1
BEGIN
    SELECT RAISE(ABORT, 'Impossible de supprimer le profil administrateur par défaut');
END;

CREATE TRIGGER IF NOT EXISTS prevent_delete_default_queue_state
BEFORE DELETE ON queue_state
FOR EACH ROW
WHEN OLD.profil_id = 1
BEGIN
    SELECT RAISE(ABORT, 'Action interdite : Impossible de supprimer la config du profil par défaut');
END;

DROP TRIGGER IF EXISTS "trg_playlists_update";
CREATE TRIGGER trg_playlists_update 
AFTER UPDATE ON playlists
FOR EACH ROW
BEGIN
    UPDATE playlists
    SET updated_at = CURRENT_TIMESTAMP
    WHERE id = NEW.id;
END;


-- TRIGGERS FOR LIBRARY
CREATE TRIGGER trg_library_tracks_insert
AFTER INSERT ON library_tracks
FOR EACH ROW
BEGIN
  -- Update library
  UPDATE library
  SET total_tracks = total_tracks + 1
  WHERE id = NEW.library_id;

  -- Update library_artists
  UPDATE library_artists
  SET total_tracks = total_tracks + 1
  WHERE library_id = NEW.library_id
  AND artist_id = NEW.artist_id;

  -- Update library_albums
  UPDATE library_albums
  SET total_tracks = total_tracks + 1
  WHERE id = NEW.library_album_id;
END;

CREATE TRIGGER trg_library_tracks_delete
AFTER DELETE ON library_tracks
FOR EACH ROW
BEGIN
  -- Update library
  UPDATE library
  SET total_tracks = total_tracks - 1
  WHERE id = OLD.library_id;

  -- Mise à jour de library_artists
  UPDATE library_artists
  SET total_tracks = total_tracks - 1
  WHERE library_id = OLD.library_id
    AND artist_id = OLD.artist_id;

  -- Update library_albums
  UPDATE library_albums
  SET total_tracks = total_tracks - 1
  WHERE id = OLD.library_album_id;
END;

CREATE TRIGGER trg_library_albums_insert
AFTER INSERT ON library_albums
FOR EACH ROW
BEGIN
  -- Update library
  UPDATE library
  SET total_albums = total_albums + 1
  WHERE id = NEW.library_id;

  -- Update library_artists (exemple)
  UPDATE library_artists
  SET total_albums = total_albums + 1
  WHERE library_id = NEW.library_id
  AND artist_id = NEW.artist_id;
END;

CREATE TRIGGER trg_library_albums_delete
AFTER DELETE ON library_albums
FOR EACH ROW
BEGIN
  -- Update library
  UPDATE library
  SET total_albums = total_albums - 1
  WHERE id = OLD.library_id;

  -- Mise à jour de library_artists
  UPDATE library_artists
  SET total_albums = total_albums - 1
  WHERE library_id = OLD.library_id
    AND artist_id = OLD.artist_id;
END;

CREATE TRIGGER trg_library_artists_insert
AFTER INSERT ON library_artists
FOR EACH ROW
BEGIN
  UPDATE library
  SET total_artists = total_artists + 1
  WHERE id = NEW.library_id;
END;

CREATE TRIGGER trg_library_artists_delete
AFTER DELETE ON library_artists
FOR EACH ROW
BEGIN
  UPDATE library
  SET total_artists = total_artists - 1
  WHERE id = OLD.library_id;
END;

DROP TRIGGER IF EXISTS trg_library_album_artists_insert;

CREATE TRIGGER trg_library_album_artists_insert
AFTER INSERT ON library_album_artists
FOR EACH ROW
BEGIN
  -- incrémente albums pour cet artiste
  UPDATE library_artists
  SET total_albums = total_albums + 1
  WHERE library_id = NEW.library_id
    AND artist_id = NEW.artist_id;

  -- incrémente tracks existantes de l'album
  UPDATE library_artists
  SET total_tracks = total_tracks + (
      SELECT COUNT(*)
      FROM library_tracks
      WHERE library_album_id = NEW.library_album_id
  )
  WHERE library_id = NEW.library_id
    AND artist_id = NEW.artist_id;
END;

DROP TRIGGER IF EXISTS trg_library_album_artists_delete;

CREATE TRIGGER trg_library_album_artists_delete
AFTER DELETE ON library_album_artists
FOR EACH ROW
BEGIN
  -- -1 album
  UPDATE library_artists
  SET total_albums = CASE
      WHEN total_albums > 0 THEN total_albums - 1
      ELSE 0
  END
  WHERE library_id = OLD.library_id
    AND artist_id = OLD.artist_id;

  -- - (nb de tracks dans l'album)
  UPDATE library_artists
  SET total_tracks = CASE
      WHEN total_tracks - (
          SELECT COUNT(*)
          FROM library_tracks
          WHERE library_id = OLD.library_id
            AND library_album_id = OLD.library_album_id
      ) > 0
      THEN total_tracks - (
          SELECT COUNT(*)
          FROM library_tracks
          WHERE library_id = OLD.library_id
            AND library_album_id = OLD.library_album_id
      )
      ELSE 0
  END
  WHERE library_id = OLD.library_id
    AND artist_id = OLD.artist_id;
END;


-- =========================
-- lyrics
-- =========================
-- Table dédiée pour les paroles synchronisées et statiques.
-- Séparée de library_tracks pour ne pas alourdir cette table très requêtée
-- (les paroles peuvent peser 5-15 KB par morceau, soit potentiellement
-- plusieurs centaines de Mo sur une grosse bibliothèque).
--
-- Cascade : si un morceau est supprimé, ses paroles partent avec lui.
-- Si l'utilisateur réimporte plus tard, on re-fetchera.
CREATE TABLE IF NOT EXISTS lyrics (
    track_id      TEXT PRIMARY KEY,
    plain         TEXT,
    synced        TEXT,
    source        TEXT NOT NULL,
    fetched_at    INTEGER NOT NULL,
    lrclib_id     INTEGER,
    FOREIGN KEY (track_id) REFERENCES library_tracks(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_lyrics_source ON lyrics(source);
CREATE INDEX IF NOT EXISTS idx_lyrics_fetched_at ON lyrics(fetched_at);

CREATE TABLE batch_journal (
  id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
  library_id INTEGER,
  -- 'rename' | 'restructure'
  kind TEXT NOT NULL,
  -- Le motif employé, pour reconnaître un lot dans la liste.
  pattern TEXT,
  created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  total INTEGER NOT NULL DEFAULT 0,
  succeeded INTEGER NOT NULL DEFAULT 0,
  failed INTEGER NOT NULL DEFAULT 0,
  -- Renseigné une fois le lot annulé — un lot ne s'annule pas deux fois.
  undone_at DATETIME,
  FOREIGN KEY (library_id) REFERENCES library(id) ON DELETE SET NULL
);

CREATE TABLE batch_journal_items (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  batch_id TEXT NOT NULL,
  before_path TEXT NOT NULL,
  tags_before TEXT,
  after_path TEXT NOT NULL,
  -- Date de modification du fichier **juste après** l'opération. Si elle a
  -- changé depuis, le fichier a été retouché entre-temps : l'annuler le
  -- ramènerait à son ancien nom en laissant croire qu'on a tout remis en état.
  modified_at INTEGER,
  -- 'done' | 'failed' | 'undone'
  status TEXT NOT NULL DEFAULT 'done',
  error TEXT,
  FOREIGN KEY (batch_id) REFERENCES batch_journal(id) ON DELETE CASCADE
);

CREATE INDEX idx_batch_journal_items_batch ON batch_journal_items(batch_id);
CREATE INDEX idx_batch_journal_created ON batch_journal(created_at DESC);
