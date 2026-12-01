# Feuille de route — RustMusic Server

Objectif : retrouver dans le serveur toutes les fonctions de **RustMusic 0.5** (application
de bureau), adaptées à un serveur sans écran avec un client web.

- `[x]` fait · `[ ]` à faire · `[~]` commencé
- **moteur** : fourni par la crate `karbon-audio`, il reste à le brancher.
- *(0.5 : `nom`)* : la commande de RustMusic 0.5 qui sert de référence.
- **bureau → web** : la fonction existe en 0.5 sous une forme propre au bureau ; l'équivalent
  côté serveur ou navigateur est indiqué.

---

## 0. Socle

- [x] Moteur audio extrait dans `karbon-audio` (décodage, sortie bit-perfect, transcodage)
- [x] Serveur sur Karbon (config, base SQLite, CSRF, logs console + fichier)
- [x] Assistant d'installation (code d'installation, compte admin, première bibliothèque)
- [x] Connexion par nom d'utilisateur ou email, verrouillage après 5 échecs
- [x] Sessions JWT + refresh token par appareil, renouvellement, déconnexion
- [x] Mot de passe oublié et réinitialisation par email
- [x] Historique des connexions, IP et navigateur des sessions, cookies `Secure` en HTTPS
- [x] Réglages SMTP dans l'administration, email de test
- [x] Publier Karbon 0.5.2 et `karbon-audio` 0.1.1, puis passer le serveur sur les versions crates.io
- [x] Nettoyage : module `entity/` non compilé, contrôleur `library_controller` vide,
      `CoverImg` manquant, fonctions « not implemented » de la sidebar

## 1. Comptes et profils

- [x] Page « Appareils connectés » : liste des sessions et révocation appareil par appareil
- [x] Page « Historique des connexions »
- [x] Mon compte : nom affiché, email, avatar, changement de mot de passe
- [x] Gestion des utilisateurs par l'admin : création, invitation par email
      (`user_tokens.invitation`), désactivation, rôles, `must_change_password`
- [x] Profils d'écoute : création, choix, avatar, couleur, suppression
      *(0.5 : `create_profile`, `update_profile`, `profile_avatar_import`, `delete_profile`)*
- [x] Chaque profil a ses bibliothèques, playlists, favoris et récents (comme en 0.5)
- [x] Double authentification TOTP (tables `user_two_factor*` déjà prévues)

## 2. Bibliothèques

### Gestion
- [x] Créer, renommer, supprimer une bibliothèque, choisir la bibliothèque par défaut
      *(0.5 : `create_library`, `rename_library`, `remove_library`, `set_default_library`)*
- [x] Ajouter ou retirer des dossiers, déplacer la racine d'une bibliothèque (disque changé)
      *(0.5 : `add_directory`, `remove_library_dir`, `relocate_library_root`)*
- [x] Scan incrémental (seuls les fichiers nouveaux ou modifiés), rescan d'un dossier, date
      du dernier scan — **moteur** (`LibraryScanner`) *(0.5 : `rescan_library`, `rescan_library_dir`)*
- [x] Progression du scan en direct dans l'interface (WebSocket, canaux Karbon)
- [x] Surveillance des dossiers : rescan automatique quand des fichiers changent
- [x] Dossiers réseau (NAS) : préchargement pour éviter les coupures (sortie locale ; le navigateur met en tampon lui-même)
- [x] Audit de la bibliothèque : fichiers illisibles, tags manquants, doublons *(0.5 : `audit_library`)*
- [x] Statistiques de la bibliothèque *(0.5 : `get_library_stats`)*

### Vues et fiches
- [x] Morceaux : liste paginée, tri, filtres, navigation A–Z
      *(0.5 : `get_tracks_paginated`, `get_track_letter_offsets`)*
- [x] Albums : grille, filtres, fiche album (meilleure qualité, disques, label, albums similaires)
- [x] Artistes : liste, fiche artiste (portrait, discographie, « Apparaît sur », artistes similaires)
      *(0.5 : `get_artist`, `get_albums_by_artist`, `get_similar_artists`)*
- [x] Séparation des artistes multiples (« A feat. B », « A & B ») avec règles
      *(0.5 : `artist_split_command`)*
- [x] Compositeurs : liste, morceaux, portrait *(0.5 : `composer_command`)*
- [x] Genres et années *(0.5 : `get_genres`, `get_tracks_by_genre`, `get_tracks_by_years`)*
- [x] Explorateur de dossiers *(0.5 : `list_directory`, `get_tracks_by_dir`, `get_tracks_under_path`)*
- [x] Recherche instantanée (Ctrl K) dans les morceaux, albums, artistes et playlists *(0.5 : `search`)*
- [x] Albums et artistes épinglés dans la sidebar *(0.5 : `pin_album`, `pin_artist`)*
- [x] Pochettes : miniatures et versions floutées en cache, nettoyage du cache
      *(0.5 : `resolve_cover_thumbnail`, `resolve_blurred_cover`, `clean_image_cache`)*
- [x] Notes des morceaux (étoiles, demi-étoiles) *(0.5 : `set_track_rating`)*

## 3. Lecture

### Dans le navigateur (client web)
- [x] Streaming HTTP sans perte, avec reprise (`Range`) — **moteur** (`open_stream`)
- [x] Transcodage à la volée quand le navigateur ne lit pas le format (DSD, APE, WMA, DTS…)
      vers FLAC ou WAV, avec un réglage de qualité par utilisateur — **moteur**
- [x] Brancher le composant `Player` : lecture, pause, avance, volume, barre de progression
- [x] Lecture sans blanc (gapless) dans le navigateur : morceau suivant préchargé dans un second
      élément audio, relais immédiat (pas à l'échantillon près comme la sortie locale)
- [x] Chaîne audio affichée : format, profondeur, fréquence, transcodé ou non
- [x] Contrôles média du système via l'API Media Session (touches multimédia, écran de
      verrouillage) — **bureau → web** *(0.5 : SMTC, Now Playing, MPRIS)*

### Sur la carte son du serveur (lecture locale, bit-perfect)
- [x] Choix de la sortie, mode exclusif, DoP, DSD → PCM — **moteur** (`AudioPlayer`)
      *(0.5 : `get_output_devices`, `set_wasapi_exclusive_preference`, `set_dop_preference`)*
- [x] Pilotage depuis l'interface web et état en direct (Server-Sent Events)
- [x] Gapless, ReplayGain (morceau/album, pré-ampli), profils de qualité de décodage — **moteur**
      *(0.5 : `set_gapless`, `set_replay_gain_settings`, `set_audio_quality_setting`)*
- [x] Égaliseur (presets APO/AutoEQ) — **moteur**, absent de la 0.5
- [x] SACD multicanal : DoP ou downmix stéréo ITU-R BS.775 — **moteur** (sortie locale ;
      le navigateur réduit lui-même le FLAC multicanal transcodé)
- [x] Reprise de lecture au redémarrage *(0.5 : `save_playback_position`)*

### Sur les appareils du réseau
- [x] Lecteurs UPnP/DLNA (ampli réseau, TV, enceinte) : découverte, choix, lecture
      *(0.5 : `network_players_discover`, `network_player_select`)*
- [x] AirPlay *(0.5 : `set_airplay_enabled`)*
- [x] Télécommande d'ampli (Denon/Marantz, Yamaha, Sonos, WiiM…) : volume, source, pochette
      *(0.5 : `amp_remote_command`)*

## 4. File d'attente, récents, favoris

- [x] File d'attente : ajouter, retirer, réordonner, vider, aléatoire, répétition
      *(0.5 : `queue_command`, tables `queue_state`, `queue_tracks`)*
- [x] Récemment joués, par profil *(0.5 : `recent_command`)*
- [x] Titres likés *(0.5 : `add_track_liked`, `get_tracks_liked`)*
- [x] Compteur d'écoutes et dernière écoute *(0.5 : `mark_track_played`)*
- [x] Minuteur de veille *(0.5 : `SleepTimerButton`)*

## 5. Playlists

- [x] Playlists classiques : créer, renommer, réordonner, épingler, ajouter et retirer des titres
      *(0.5 : `playlist_command`)*
- [x] Playlists intelligentes : 24 champs + n'importe quel tag, groupes ET/OU imbriqués,
      limite et tri, compteur en direct *(0.5 : `smart_playlist_command`)*
- [x] Les 8 recettes : préférés, oubliés, haute résolution, plus écoutés, jamais écoutés,
      ajouts récents, artistes favoris, styles favoris
- [x] Mix du jour et mix par genre, avec variété *(0.5 : `get_mix_tracks`, `get_mix_genres`, `mix_variety`)* — sur l'accueil
- [x] Import et export M3U *(0.5 : `playlist_import_m3u`, `playlist_export_m3u`)*
- [x] Export automatique des playlists vers un dossier *(0.5 : `playlist_auto_export_run`)* — dossier, format et
      « Exporter maintenant » dans Réglages › Serveur
- [x] Export et import des réglages et playlists *(0.5 : `export_settings_and_playlists`)*

## 6. Tags, pochettes et paroles

- [x] Lecture et écriture des tags, pour un morceau ou par lot — **moteur** (`metadata`)
      → écriture réservée aux administrateurs (fichiers partagés du serveur)
      *(0.5 : `tag_command`, `write_tags_batch`)*
- [x] Atelier de tags façon tableur *(0.5 : `read_workshop_tracks`)*
- [x] Renommage et rangement des fichiers selon un modèle, avec aperçu *(0.5 : `rename_command`)*
- [x] Journal des opérations par lot et annulation *(0.5 : `list_batch_journal`, `undo_batch`)*
- [x] Nettoyage des tags *(0.5 : `clean_tags`)*
- [x] Recherche de métadonnées et pochettes via Deezer, sans compte
      *(0.5 : `metadata_search_albums`, `metadata_match_album`, `search_deezer_covers`)*
- [x] Pochettes : intégrée, `cover.jpg`/`folder.jpg`, Deezer ou fichier envoyé
      *(0.5 : `set_album_cover`, `fetch_all_album_covers`)*
- [x] Portraits d'artistes *(0.5 : `fetch_artist_image`, `search_artist_portraits`)*
- [x] Paroles synchronisées : fichier `.lrc`, tag du fichier, LRCLIB
      *(0.5 : `get_lyrics`, `refresh_lyrics`, `core/audio_lyrics`)*
- [x] Panneau des paroles qui défilent dans le lecteur web
- [x] Paroles traduites : fichiers posés à côté du morceau (`Titre.en.lrc`…), affichés sous
      la ligne chantée

## 7. Accueil et découverte

- [x] Accueil réel (aujourd'hui avec des données fictives) : reprendre, récents, récemment
      ajoutés, mix, genres, playlists *(0.5 : `ui/templates/home`)*
- [x] Statistiques d'écoute

## 8. En ligne (désactivables, comme en 0.5)

- [x] Podcasts : recherche, top, abonnement, épisodes, position et vitesse, chapitres,
      téléchargements, OPML *(0.5 : `podcast_command`)*
- [x] Radios : recherche, top, favoris, titres diffusés, historique, choix du flux
      *(0.5 : `radio_command`)*
- [x] Scrobbling Last.fm et ListenBrainz, par utilisateur *(0.5 : `scrobble_command`)*
- [x] Radios en HLS lues dans le navigateur : listes réécrites par le relais, hls.js quand le
      navigateur ne lit pas le HLS lui-même

## 9. Réseau et interopérabilité

- [x] Serveur DLNA/UPnP intégré (fichiers envoyés intacts) — bibliothèques partagées au choix *(0.5 : `dlna_command`)*
- [x] **API compatible Subsonic** (nouveau : rôle de serveur) pour les applications mobiles
      existantes (DSub, Symfonium, play:Sub…)

## 10. Interface web

- [x] Thèmes sombre, clair et contraste élevé (bouton « thème » déjà présent)
- [x] Langues : français, anglais, espagnol, allemand, italien *(0.5 : `ui/translations`)* —
      dictionnaires de la 0.5 + libellés et messages du serveur, choix dans le menu du profil
- [x] Raccourcis clavier
- [x] Mini-lecteur → **bureau → web** : application installable (PWA) avec un mode compact
- [x] Interface utilisable sur mobile (sidebar repliable, burger déjà présent)
- [x] Tâches en cours (scan, pochettes, lot de tags) avec annulation
      *(0.5 : `StatusTasks`, `cancel_task`, `cancel_batch`)*

## 11. Administration du serveur

- [x] Réglages audio de la sortie locale (sortie, exclusif, DoP, qualité, ReplayGain, gapless)
- [x] Réglages généraux : nom du serveur, adresse publique (Envoi d'emails), fonctions en ligne activables
- [x] Journaux consultables depuis l'interface
- [x] Réinitialisation du serveur *(0.5 : `reset_application`)*
- [x] Mises à jour : vérification et « Quoi de neuf » *(0.5 : `controller/updates`)*

## 12. Production et déploiement

- [x] Interface servie par le binaire (`adapter-static` + build embarqué ; TODO dans
      `server_bundle.rs`), plus besoin de Vite en production
- [x] Service Windows, service systemd, image Docker x86_64 et ARM64 (NAS, Raspberry Pi)
- [x] Documentation HTTPS derrière un reverse proxy (`TRUSTED_PROXIES`, `X-Forwarded-Proto`)
- [x] Sauvegarde et restauration de la base
- [x] CI GitHub Actions (Windows, Linux, macOS) — clone karbon et karbon-audio à côté
      tant qu'ils ne sont pas publiés (§0)

## Hors périmètre (propre au bureau)

Connexion à d'autres serveurs (Subsonic/Navidrome, Jellyfin) et écoute hors ligne : des fonctions
de client en 0.5, laissées aux applications (le serveur expose lui-même l'API Subsonic).

Boutons de fenêtre, icône de la zone de notification, mode compact de la fenêtre, lancement
au démarrage de la session, effets de lumière : ils n'ont pas de sens pour un serveur.
L'équivalent web est noté plus haut quand il existe (PWA, Media Session).
