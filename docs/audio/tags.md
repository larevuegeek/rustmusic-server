# Métadonnées et tags

[Index](README.md)

Le format, le codec et les tags répondent à trois questions différentes : comment le fichier est organisé, comment le son est représenté, comment le morceau est décrit.

Les métadonnées ne sont pas toujours placées après l'audio. Notre détecteur devra parfois les parcourir avant de rencontrer une trame sonore.

## ID3v2 au début d'un fichier

Positions relatives au début du tag :

| Indices inclus | Champ |
| --- | --- |
| 0–2 | `ID3` |
| 3 | Version majeure, par exemple 3 ou 4 |
| 4 | Révision |
| 5 | Drapeaux |
| 6–9 | Taille sur quatre octets *synchsafe* |
| 10… | Contenu du tag |

Synchsafe signifie ici que chaque octet apporte 7 bits utiles et que son bit de poids fort doit être nul. Pour les octets `a, b, c, d` :

```text
taille = a × 2097152 + b × 16384 + c × 128 + d
```

Exemple inventé : `[0, 0, 1, 0]` annonce 128 octets de contenu, pas 256. En v2.3, la taille exclut l'en-tête de 10 octets. [Spécification ID3v2.3](https://id3.org/id3v2.3.0).

En v2.4, un drapeau peut annoncer un footer de 10 octets, également exclu de cette taille. Les règles de taille des frames internes changent entre versions : ne pas écrire un parseur commun sans examiner la version. [Structure ID3v2.4](https://id3.org/id3v2.4.0-structure).

## Conséquence pour notre détection

Le module [`audio/tags/id3_detector.rs`](../../backend/src/audio/tags/id3_detector.rs) regroupe les règles ID3. `has_id3_tag(header)` vérifie uniquement le préfixe `ID3` et renvoie un booléen ; il ne garantit pas la validité du tag. `initial_id3_len(header)` vérifie l'en-tête et calcule la longueur totale. `skip_id3_tag(&mut source, &mut header)` regroupe la détection du préfixe, le calcul de taille, le contrôle des limites du fichier, le saut et la relecture d'au plus 16 octets dans le même tampon. Il doit être appelé juste après la lecture initiale, avec le curseur immédiatement après les octets présents dans `header`. Sans préfixe ID3, il ne modifie ni le tampon ni le curseur. Le lecteur audio appelle cette fonction avant de détecter le format.

`ID3` indique un tag possible, pas nécessairement un MP3. Notre lecteur vérifie désormais l'en-tête des versions 2.3/2.4 et les limites du fichier, saute un tag initial avec `seek`, puis examine jusqu'à 16 octets après celui-ci. Les éventuels 10 octets du footer v2.4 sont inclus dans le saut. Il ne charge ni ne valide le contenu du tag ou du footer. Les autres versions et plusieurs tags successifs restent à traiter. La signature audio après le saut décide du résultat : un en-tête MPEG plausible reste un `Candidate(MpegAudio)`.

DSF utilise un pointeur vers ses tags ; FLAC, Vorbis, Opus, MPEG-4 et ASF ont leurs propres emplacements et structures de métadonnées. Consulter leurs fiches avant d'écrire un lecteur de tags générique.

Si le format reste inconnu après le saut, le lecteur audio recherche désormais trois en-têtes MPEG cohérents dans une fenêtre totale d'au maximum 64 Kio à partir de cette position. Une suite trouvée donne `Detected(MpegAudio)`, sans validation du contenu audio ni des CRC. Cette recherche vit dans `audio/source/codec/mpeg_audio/mpeg_audio_detector.rs`, séparément du traitement des tags ID3.
