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

-- Schéma complet du serveur, en un seul fichier (projet sans installation antérieure) :
-- tables, puis index, données de départ, déclencheurs et vues.

-- ═══ Tables ═══

CREATE TABLE users (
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

CREATE TABLE roles (
    id          CHAR(36)      NOT NULL,
    -- Identifiant technique, stable : c'est lui que le code teste.
    code        VARCHAR(50)   NOT NULL,
    label       VARCHAR(100)  NOT NULL,
    description VARCHAR(255),
    PRIMARY KEY (id)
);

CREATE TABLE user_roles (
    user_id CHAR(36) NOT NULL,
    role_id CHAR(36) NOT NULL,
    granted_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, role_id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY (role_id) REFERENCES roles(id) ON DELETE CASCADE
);

CREATE TABLE user_device_sessions (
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

CREATE TABLE user_two_factor (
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

CREATE TABLE user_totp_recovery (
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

CREATE TABLE user_two_factor_codes (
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

CREATE TABLE user_tokens (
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

CREATE TABLE user_login_history (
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

CREATE TABLE user_preferences (
    user_id           CHAR(36)  NOT NULL,
    -- Une connexion depuis un appareil inconnu : c'est le signal qui compte.
    notify_new_login  TINYINT   NOT NULL DEFAULT 1,
    notify_scan_done  TINYINT   NOT NULL DEFAULT 0,
    updated_at        DATETIME  NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE TABLE user_libraries (
    user_id     CHAR(36)    NOT NULL,
    library_id  CHAR(36)    NOT NULL,
    -- 'read' | 'write'. « write » autorisera la correction des tags depuis le
    -- client web ; rien ne le lit encore.
    permission  VARCHAR(16) NOT NULL DEFAULT 'read',
    created_at  DATETIME    NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (user_id, library_id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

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
    updated_at DATETIME NULL, is_default INTEGER NOT NULL DEFAULT 0, server_id INTEGER NULL REFERENCES media_servers(id) ON DELETE CASCADE, remote_folder_id TEXT NULL,
    FOREIGN KEY (profil_id) REFERENCES profil(id)
        ON DELETE CASCADE
        ON UPDATE CASCADE
);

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
    updated_at DATETIME NULL, is_smart INTEGER NOT NULL DEFAULT 0, rules TEXT NULL, pinned INTEGER NOT NULL DEFAULT 1, is_mix INTEGER NOT NULL DEFAULT 0, server_id INTEGER NULL REFERENCES media_servers(id) ON DELETE CASCADE, remote_id TEXT NULL, remote_extra TEXT NULL, source_id INTEGER NOT NULL DEFAULT 0, auto_export INTEGER NOT NULL DEFAULT 0, export_file TEXT NULL,

    FOREIGN KEY (profil_id) REFERENCES profil(id)
        ON DELETE CASCADE
        ON UPDATE CASCADE,

    FOREIGN KEY (library_id) REFERENCES library(id)
        ON DELETE SET NULL
        ON UPDATE CASCADE
);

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

-- Préférences d'un profil d'écoute (accueil, effets, apparence…) : des paires
-- clé/valeur, comme les réglages de RustMusic 0.4, mais propres à chaque profil.
-- Les réglages du serveur restent dans `settings`.
CREATE TABLE profil_settings (
    profil_id INTEGER NOT NULL,
    key       TEXT    NOT NULL,
    value     TEXT    NOT NULL,
    PRIMARY KEY (profil_id, key),
    FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE
);

CREATE TABLE queue_state (
    profil_id INTEGER PRIMARY KEY,
    current_index INTEGER NOT NULL DEFAULT -1,
    is_shuffled BOOLEAN NOT NULL DEFAULT 0,
    repeat_mode TEXT NOT NULL DEFAULT 'off',
    FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE
);

CREATE TABLE queue_tracks (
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

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT
);

CREATE TABLE track_liked (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  profil_id INTEGER NOT NULL,
  library_cache_id INTEGER,
  path TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, source_id INTEGER NOT NULL DEFAULT 0,
  FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE,
  FOREIGN KEY (library_cache_id) REFERENCES library_cache(id) ON DELETE SET NULL,

  UNIQUE(profil_id, path)
);

CREATE TABLE lyrics (
    track_id      TEXT PRIMARY KEY,
    plain         TEXT,
    synced        TEXT,
    source        TEXT NOT NULL,
    fetched_at    INTEGER NOT NULL,
    lrclib_id     INTEGER,
    FOREIGN KEY (track_id) REFERENCES library_tracks(id) ON DELETE CASCADE
);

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
  rating REAL,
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

CREATE TABLE library_albums (
  id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
  library_id INTEGER NOT NULL,
  artist_id TEXT NOT NULL,
  title TEXT NOT NULL,
  title_normalized TEXT NOT NULL,
  album_dir TEXT,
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
  UNIQUE (library_id, title_normalized, album_dir)
);

CREATE TABLE library_pins (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  library_id INTEGER NOT NULL,
  library_album_id TEXT NULL,
  artist_id TEXT NULL,
  position INTEGER NOT NULL DEFAULT 0,
  created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (library_id) REFERENCES library(id) ON DELETE CASCADE,
  FOREIGN KEY (library_album_id) REFERENCES library_albums(id) ON DELETE CASCADE,
  FOREIGN KEY (artist_id) REFERENCES artists(id) ON DELETE CASCADE,
  CHECK ((library_album_id IS NULL) <> (artist_id IS NULL)),
  UNIQUE (library_id, library_album_id),
  UNIQUE (library_id, artist_id)
);

CREATE TABLE podcasts (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  profil_id INTEGER NOT NULL,
  feed_url TEXT NOT NULL,
  title TEXT NOT NULL,
  author TEXT NULL,
  description TEXT NULL,
  image_url TEXT NULL,
  cover_path TEXT NULL,
  link TEXT NULL,
  language TEXT NULL,
  -- Validateurs HTTP : un flux inchangé n'est pas retéléchargé.
  etag TEXT NULL,
  last_modified TEXT NULL,
  checked_at DATETIME NULL,
  auto_download INTEGER NOT NULL DEFAULT 0,
  position INTEGER NOT NULL DEFAULT 0,
  created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP, pinned INTEGER NOT NULL DEFAULT 0, listen_hidden_at DATETIME NULL, playback_speed REAL NULL,
  FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE,
  UNIQUE (profil_id, feed_url)
);

CREATE TABLE podcast_episodes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  podcast_id INTEGER NOT NULL,
  -- Identifiant stable donné par le flux (à défaut, l'adresse du fichier).
  guid TEXT NOT NULL,
  title TEXT NOT NULL,
  -- HTML du flux, tel quel : nettoyé à l'affichage.
  description TEXT NULL,
  -- Texte brut court, pour les listes.
  summary TEXT NULL,
  published_at DATETIME NULL,
  duration INTEGER NULL,
  audio_url TEXT NOT NULL,
  audio_type TEXT NULL,
  audio_size INTEGER NULL,
  image_url TEXT NULL,
  season INTEGER NULL,
  episode INTEGER NULL,
  -- Fichier téléchargé, s'il l'est.
  file_path TEXT NULL,
  -- Secondes écoutées.
  position REAL NOT NULL DEFAULT 0,
  played INTEGER NOT NULL DEFAULT 0,
  played_at DATETIME NULL,
  -- Paru depuis l'abonnement et pas encore écouté : le badge « nouveaux ».
  is_new INTEGER NOT NULL DEFAULT 0, local_path TEXT NULL, chapters_url TEXT NULL, chapters TEXT NULL,
  FOREIGN KEY (podcast_id) REFERENCES podcasts(id) ON DELETE CASCADE,
  UNIQUE (podcast_id, guid)
);

CREATE TABLE radio_stations (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  profil_id INTEGER NOT NULL,
  -- Identifiant Radio Browser ; NULL pour une adresse collée.
  uuid TEXT NULL,
  name TEXT NOT NULL,
  stream_url TEXT NOT NULL,
  homepage TEXT NULL,
  favicon_url TEXT NULL,
  logo_path TEXT NULL,
  country_code TEXT NULL,
  -- Genres séparés par des virgules.
  tags TEXT NOT NULL DEFAULT '',
  codec TEXT NULL,
  bitrate INTEGER NULL,
  reduced_quality INTEGER NOT NULL DEFAULT 0,
  position INTEGER NOT NULL DEFAULT 0,
  last_played_at DATETIME NULL,
  created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE,
  UNIQUE (profil_id, stream_url)
);

CREATE TABLE radio_recent (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  profil_id INTEGER NOT NULL,
  uuid TEXT NULL,
  name TEXT NOT NULL,
  stream_url TEXT NOT NULL,
  homepage TEXT NULL,
  favicon_url TEXT NULL,
  logo_path TEXT NULL,
  country_code TEXT NULL,
  tags TEXT NOT NULL DEFAULT '',
  codec TEXT NULL,
  bitrate INTEGER NULL,
  reduced_quality INTEGER NOT NULL DEFAULT 0,
  played_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE,
  UNIQUE (profil_id, stream_url)
);

CREATE TABLE media_servers (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  profil_id INTEGER NOT NULL,
  name TEXT NOT NULL,
  url TEXT NOT NULL,
  username TEXT NOT NULL,
  token TEXT NULL,
  salt TEXT NULL,
  api_key TEXT NULL,
  -- Désactivé : ses bibliothèques disparaissent du sélecteur, sans rien perdre.
  enabled INTEGER NOT NULL DEFAULT 1,
  server_type TEXT NULL,
  server_version TEXT NULL,
  open_subsonic INTEGER NOT NULL DEFAULT 0,
  -- Extensions OpenSubsonic, séparées par des virgules.
  extensions TEXT NOT NULL DEFAULT '',
  -- Transcodage demandé au serveur ; NULL = fichier d'origine.
  transcode_format TEXT NULL,
  transcode_bitrate INTEGER NULL,
  last_sync_at DATETIME NULL,
  created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP, kind TEXT NOT NULL DEFAULT 'subsonic', user_id TEXT NULL, pin_playlists INTEGER NOT NULL DEFAULT 0, device_id TEXT NULL,
  FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE,
  UNIQUE (profil_id, url, username)
);

CREATE TABLE server_outbox (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  server_id INTEGER NOT NULL,
  -- star | unstar | rating | scrobble
  action TEXT NOT NULL,
  song_id TEXT NOT NULL,
  -- Note 0 à 5, ou instant de l'écoute (millisecondes).
  value INTEGER NULL,
  created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (server_id) REFERENCES media_servers(id) ON DELETE CASCADE
);

CREATE TABLE offline_tracks (
  -- Chemin `subsonic://…` du morceau.
  path TEXT PRIMARY KEY,
  server_id INTEGER NOT NULL,
  -- Fichier téléchargé ; NULL tant qu'il est en attente.
  file TEXT NULL,
  size INTEGER NULL,
  added_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (server_id) REFERENCES media_servers(id) ON DELETE CASCADE
);

CREATE TABLE radio_titles (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  profil_id INTEGER NOT NULL,
  station TEXT NOT NULL,
  stream_url TEXT NOT NULL,
  title TEXT NOT NULL,
  played_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE
);

CREATE TABLE recent_files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profil_id INTEGER NOT NULL,
    library_cache_id INTEGER NULL,
    path TEXT NOT NULL,
    last_played_at DATETIME NOT NULL,
    last_position REAL DEFAULT 0,
    play_count INTEGER DEFAULT 1,
    source_id INTEGER NOT NULL DEFAULT 0,
    UNIQUE (profil_id, path),
    FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE,
    FOREIGN KEY (library_cache_id) REFERENCES library_cache(id) ON DELETE CASCADE
);

CREATE TABLE scrobble_accounts (
  profil_id INTEGER NOT NULL,
  service TEXT NOT NULL,
  token TEXT NOT NULL,
  user_name TEXT NOT NULL,
  -- Annoncer aussi le morceau en cours.
  now_playing INTEGER NOT NULL DEFAULT 1,
  created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP, api_key TEXT NULL, api_secret TEXT NULL,
  PRIMARY KEY (profil_id, service),
  FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE
);

CREATE TABLE scrobble_queue (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  profil_id INTEGER NOT NULL,
  service TEXT NOT NULL,
  listened_at INTEGER NOT NULL,
  artist TEXT NOT NULL,
  title TEXT NOT NULL,
  album TEXT NULL,
  duration_ms INTEGER NULL,
  FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE
);

CREATE TABLE artist_check_runs (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  started_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  finished_at DATETIME NULL,
  checked INTEGER NOT NULL DEFAULT 0,
  -- Interrompue (hors connexion…) : le reste sera vérifié la fois suivante.
  error TEXT NULL
);

CREATE TABLE artist_split_rules (
  -- Nom en minuscules, sans espaces autour.
  name_key TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  -- whole (un seul artiste) | split (plusieurs) | unknown (à vérifier)
  decision TEXT NOT NULL,
  -- Les artistes, en JSON ; pour « unknown », la découpe proposée.
  parts TEXT NULL,
  -- tag (ARTISTS) | musicbrainz | user
  source TEXT NOT NULL,
  run_id INTEGER NULL REFERENCES artist_check_runs(id) ON DELETE SET NULL,
  updated_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE composer_images (
  -- Nom normalisé, comme `artists.name_normalized`.
  name_key TEXT PRIMARY KEY,
  -- Chemin de la photo ; "" = cherchée sans résultat.
  image_url TEXT NOT NULL,
  updated_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE subsonic_credentials (
  profil_id INTEGER PRIMARY KEY,
  login TEXT NOT NULL UNIQUE,
  password TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  last_used_at TEXT NULL,
  FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE
);

-- ═══ Index ═══

CREATE UNIQUE INDEX idx_users_username ON users(username);
CREATE UNIQUE INDEX idx_users_email ON users(email);
CREATE UNIQUE INDEX idx_roles_code ON roles(code);
CREATE INDEX idx_user_roles_role ON user_roles(role_id);
CREATE UNIQUE INDEX idx_sessions_token ON user_device_sessions(token_hash);
CREATE INDEX idx_sessions_user ON user_device_sessions(user_id);
CREATE INDEX idx_sessions_expires ON user_device_sessions(expires_at);
CREATE UNIQUE INDEX idx_totp_recovery_unique ON user_totp_recovery(user_id, code_hash);
CREATE INDEX idx_totp_recovery_unused ON user_totp_recovery(user_id, used_at);
CREATE INDEX idx_2fa_codes_user ON user_two_factor_codes(user_id, expires_at);
CREATE UNIQUE INDEX idx_user_tokens_hash ON user_tokens(token_hash);
CREATE INDEX idx_user_tokens_user ON user_tokens(user_id, token_type);
CREATE INDEX idx_login_history_user ON user_login_history(user_id, created_at);
CREATE INDEX idx_login_history_date ON user_login_history(created_at);
CREATE INDEX idx_login_history_ip ON user_login_history(ip_address, created_at);
CREATE INDEX idx_user_libraries_library ON user_libraries(library_id);
CREATE UNIQUE INDEX idx_artists_name_normalized
ON artists(name_normalized);
CREATE INDEX idx_artists_musicbrainz ON artists(musicbrainz_id);
CREATE INDEX idx_library_position ON library(position);
CREATE INDEX idx_library_profil_id ON library(profil_id);
CREATE UNIQUE INDEX uniq_library_name_per_profil
ON library(profil_id, name);
CREATE INDEX idx_laa_library_artist_album
ON library_album_artists(library_id, artist_id, library_album_id);
CREATE INDEX idx_laa_album_id
ON library_album_artists(library_album_id);
CREATE INDEX idx_library_artists_artist ON library_artists(artist_id);
CREATE INDEX idx_library_artists_created_at ON library_artists(created_at);
CREATE INDEX idx_library_artists_library ON library_artists(library_id);
CREATE INDEX idx_library_title ON library_cache(title);
CREATE INDEX idx_library_artist ON library_cache(artist);
CREATE INDEX idx_library_album ON library_cache(album);
CREATE INDEX idx_library_dirs_active ON library_dirs(library_id, is_active);
CREATE INDEX idx_library_dirs_library ON library_dirs(library_id);
CREATE INDEX idx_library_files_hash ON library_files(file_hash);
CREATE INDEX idx_library_files_library ON library_files(library_id);
CREATE INDEX idx_library_files_parent ON library_files(library_dir_id);
CREATE INDEX idx_library_files_status ON library_files(library_id, status);
CREATE INDEX idx_lta_track_id
ON library_track_artists (library_track_id);
CREATE INDEX idx_lta_artist_id
ON library_track_artists (artist_id);
CREATE INDEX idx_lta_library_id
ON library_track_artists (library_id);
CREATE INDEX idx_lta_library_track
ON library_track_artists (library_id, library_track_id);
CREATE INDEX idx_playlist_items_playlist
    ON playlist_items(playlist_id);
CREATE INDEX idx_playlist_items_sort
    ON playlist_items(playlist_id, sort_index);
CREATE INDEX idx_profil_user ON profil(user_id);
CREATE INDEX idx_profil_active ON profil(is_active);
CREATE INDEX idx_profil_name ON profil(name);
CREATE INDEX idx_queue_tracks_profil_position 
ON queue_tracks(profil_id, position);
CREATE INDEX idx_lyrics_source ON lyrics(source);
CREATE INDEX idx_lyrics_fetched_at ON lyrics(fetched_at);
CREATE INDEX idx_batch_journal_items_batch ON batch_journal_items(batch_id);
CREATE INDEX idx_batch_journal_created ON batch_journal(created_at DESC);
CREATE UNIQUE INDEX uniq_library_default_per_profil
ON library(profil_id) WHERE is_default = 1;
CREATE INDEX idx_library_tracks_album ON library_tracks(library_album_id);
CREATE INDEX idx_library_tracks_artist ON library_tracks(artist_id);
CREATE INDEX idx_library_tracks_library ON library_tracks(library_id);
CREATE INDEX idx_library_tracks_played ON library_tracks(last_played_at);
CREATE INDEX idx_library_tracks_title ON library_tracks(title_normalized);
CREATE INDEX idx_lt_library_id ON library_tracks(library_id);
CREATE INDEX idx_lt_file_id ON library_tracks(file_id);
CREATE INDEX idx_lt_cache_id ON library_tracks(cache_id);
CREATE INDEX idx_lt_play_count ON library_tracks(library_id, play_count DESC);
CREATE INDEX idx_lt_artist_id ON library_tracks(artist_id);
CREATE INDEX idx_lt_album_id ON library_tracks(library_album_id);
CREATE INDEX idx_library_albums_artist ON library_albums(artist_id);
CREATE INDEX idx_library_albums_library ON library_albums(library_id);
CREATE INDEX idx_library_albums_year ON library_albums(year);
CREATE INDEX idx_library_albums_library_title ON library_albums(library_id, title_normalized);
CREATE INDEX idx_library_pins_library ON library_pins(library_id);
CREATE INDEX idx_podcasts_profil ON podcasts(profil_id);
CREATE INDEX idx_podcast_episodes_published ON podcast_episodes(podcast_id, published_at DESC);
CREATE INDEX idx_podcast_episodes_local_path ON podcast_episodes(local_path);
CREATE INDEX idx_radio_stations_profil ON radio_stations(profil_id, position);
CREATE INDEX idx_radio_recent_profil ON radio_recent(profil_id, played_at);
CREATE INDEX idx_server_outbox_server ON server_outbox(server_id, id);
CREATE UNIQUE INDEX idx_playlists_remote ON playlists(server_id, remote_id);
CREATE INDEX idx_offline_tracks_server ON offline_tracks(server_id);
CREATE INDEX idx_radio_titles_profil ON radio_titles(profil_id, id DESC);
CREATE INDEX idx_track_liked_source ON track_liked (profil_id, source_id, created_at DESC);
CREATE INDEX idx_playlists_source ON playlists (profil_id, source_id);
CREATE INDEX idx_recent_files_profile ON recent_files (profil_id, source_id, last_played_at DESC);
CREATE INDEX idx_recent_files_cache ON recent_files (library_cache_id);
CREATE INDEX idx_scrobble_queue ON scrobble_queue (profil_id, service, listened_at);
CREATE INDEX idx_artist_split_rules_run ON artist_split_rules (run_id);
CREATE INDEX idx_lt_library_title ON library_tracks(library_id, title_normalized);

-- ═══ Données de départ ═══
-- Le profil par défaut, rattaché au compte administrateur par l'assistant d'installation.

INSERT INTO profil (id, name, color, is_active, role) VALUES (1, 'Default', '#22c55e', 1, 'admin');
INSERT INTO queue_state (profil_id, current_index, is_shuffled, repeat_mode) VALUES (1, -1, 0, 'off');

-- ═══ Déclencheurs ═══

CREATE TRIGGER prevent_delete_admin_profil
BEFORE DELETE ON profil
FOR EACH ROW
WHEN OLD.id = 1
BEGIN
    SELECT RAISE(ABORT, 'Impossible de supprimer le profil administrateur par défaut');
END;

CREATE TRIGGER prevent_delete_default_queue_state
BEFORE DELETE ON queue_state
FOR EACH ROW
WHEN OLD.profil_id = 1
BEGIN
    SELECT RAISE(ABORT, 'Action interdite : Impossible de supprimer la config du profil par défaut');
END;

CREATE TRIGGER trg_playlists_update 
AFTER UPDATE ON playlists
FOR EACH ROW
BEGIN
    UPDATE playlists
    SET updated_at = CURRENT_TIMESTAMP
    WHERE id = NEW.id;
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

-- Cache des conversions : les fichiers convertis pour le téléchargement (DSD → FLAC,
-- pistes d'images SACD, AAC…), rangés sous `<clé>.<flac|wav|aac>` dans le dossier du
-- cache. Une ligne par fichier présent sur le disque ; la clé condense le chemin en
-- bibliothèque, la taille et la date du fichier source, le format et ses limites.
-- `track_id` n'est pas une clé étrangère : un rescan peut renuméroter les morceaux,
-- le fichier converti reste valable tant que la source n'a pas changé.
CREATE TABLE transcode_cache (
    key          TEXT    PRIMARY KEY,
    track_id     TEXT,
    source_path  TEXT    NOT NULL,
    format       TEXT    NOT NULL,
    bitrate      INTEGER,
    size         INTEGER NOT NULL,
    created_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    last_used_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    hits         INTEGER NOT NULL DEFAULT 0
);

-- Purge : les moins récemment servis partent les premiers.
CREATE INDEX idx_transcode_cache_last_used ON transcode_cache(last_used_at);
