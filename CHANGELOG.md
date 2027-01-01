# Changelog

All notable changes to RustMusic Server are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.5.22] - 2027-01-01

### Added

- Smart playlists and mixes: the Year field can be compared (greater than, at least, less than, at
  most, between). "Year between 1945 and 1969" now takes one condition. The Android app offers these
  operators without an update.
- Start a mix from a track, an album or an artist: in their menu, and with a button on the artist page.
  RustMusic draws 50 tracks close to it from your library, by genre, period and artist. A rare genre
  counts more than a very common one. Thanks to @Santyjazz.
- Endless playback: on the last track of the queue, RustMusic adds 20 similar tracks from your library,
  and so on. They show in the queue, which can still be edited. A track already in the queue does not
  come back while there are others. Off by default: turn it on with the ∞ button of the queue, or in
  Settings, General, Playback. Thanks to @Santyjazz.
- Add the current track to a playlist: the button of the player is now a small "+", after the year and the
  genre. Its menu shows the covers of the playlists. From eight playlists on, the last used come first and
  a search field appears: type a few letters, then Enter.
- Subsonic apps: "similar songs" (`getSimilarSongs`, `getSimilarSongs2`) returns a mix for a track, an
  album or an artist. The list was always empty.
- API: `GET /api/playlists/smart/vocabulary` has a new `year` field kind, with its own operators.
- API: `POST /api/libraries/{id}/mix/related` (a mix from `track`, `albums` or `artist`) and
  `POST /api/playback/more-like` (what follows the `paths` of a queue).

### Fixed

- Large libraries: the home page, albums, artists, genres and mixes read the tags of every track again,
  most of the database each time. They now read only what they show. The database is prepared once, at
  the first start. Thanks to @Santyjazz.
- Unreadable covers: an image preceded by its description in the file is now found. Data that is not an
  image is ignored, and the cover of the folder is used instead. Thanks to @Santyjazz.
- Statistics: the ranking of the most played tracks was always empty.
- Ratings written in the files (`RATING` out of 5 or out of 100, `FMPS_RATING`, `POPM` in MP3 files…)
  were ignored. They are now read when a track is scanned, and added once to the tracks already in
  the library, without a new scan. Tracks rated in RustMusic keep their rating.
- A rating changed in the file by another program is picked up by the next scan, unless the track
  was rated in RustMusic.
- Smart playlists and mixes: "between" was refused when it came from the Android app.

## [0.5.21] - 2026-12-28

### Added

- Folders view: "Play next" and "Add all to queue" for the open folder, and a menu (right-click) on
  each folder. Subfolders are included and the current track keeps playing.
- Lyrics: an offset from -2 to +2 seconds in the lyrics menu, for speakers and headphones that play
  late. It moves the current line, word-by-word lyrics and the mini player, and is kept in the
  browser of each device.
- Queue: a menu (right-click) on the next tracks plays a track next, moves it up or down, or removes
  it. In the mini player, Alt with the up and down arrows moves the focused track.
- Low-power mode (Settings, Appearance): one switch turns off blurred backgrounds, animations and
  decorations. The other appearance settings are kept and come back when it is switched off.
- Network players: a track the player accepts, then refuses or stops at once, is played again once
  as WAV. That format is then sent as WAV to this player until the server stops. The network
  playback screen shows the conversion ("ALAC → WAV").
- AirPlay 2, on trial and off by default (Settings, Network): plays on devices that no longer accept
  the first version, such as the Apple TV. The device shows a code, entered once in RustMusic. Tried
  on one Apple TV only; some devices (Sonos Era, Samsung) are not supported yet. The server needs
  host networking and must accept incoming UDP from the local network. With the setting off, AirPlay
  works as before.
- API: `GET /api/network` has a new `converted` field.
- API: `airplay2` in the network settings (optional when saving) and on the device, `error` in
  `GET /api/network`, and routes to pair an AirPlay 2 device (`POST /api/network/pairing`,
  `POST /api/network/pairing/code`, `DELETE /api/network/pairing/{attempt}`,
  `DELETE /api/network/paired`).

### Changed

- Dragging a track in the queue scrolls the list near its edges, Escape cancels the move, and the
  handle is always visible on touch screens.
- The mouse wheel changes the volume by 5 over every volume slider, or by 1 with Shift, and no
  longer scrolls the page.
- The "Visual effects" setting is replaced by the low-power mode. "Reduced" still applies as such.
- Network players: a whole track converted to WAV now announces its size and accepts seeking, like a
  file. A format the player announces under another name is sent as is instead of being converted to
  AAC.

### Fixed

- Very long tracks (DJ sets, live recordings): a track whose length was missing or wrong in the
  library (MP3 files joined together or without an index, FLAC and WAV files recorded live) showed
  no time or 0:01, and the seek bar went back to the start. The length is now found when the track
  is scanned or played, and the library is corrected without a new scan. On the server's own
  output, these tracks are no longer cut short.
- Lyrics: the `[offset:]` tag of `.lrc` files is now applied.
- A track that starts while another one is being dragged in the queue no longer shifts the move.

## [0.5.20] - 2026-12-27

### Added

- API: several tracks can be added to a playlist (`POST /api/playlists/{id}/tracks/batch`) or to
  the liked tracks (`POST /api/playlists/liked/batch`) in one request. Tracks already there are
  skipped instead of failing. The web interface and the mobile apps use it for large selections.
- API: `POST /api/tags/writable` tells which tracks of a selection can have their tags edited, in
  one request.

### Changed

- Deleting an account now deletes its profiles too, with their libraries, playlists, liked tracks
  and downloaded episodes; music files are never touched. The server's original profile cannot be
  deleted: it moves to the administrator who deletes the account. The confirmation says so.
- Only administrators and the account whose library is being scanned can stop a scan.
- A two-factor code works only once. Signing in on a second device means waiting for the next code.
- Sign-in history and ended sessions are erased after 90 days.
- The web interface is now built with SvelteKit 3. Nothing changes in how it looks or works.

### Fixed

- Adding a track to a playlist that already has it, or liking a track twice (Subsonic apps
  included), no longer answers with an error. The web interface says when tracks were already in
  the playlist.
- Accounts: changing the password no longer signs out the device that asked for it. Disabling an
  account closes its sessions and its Subsonic access. Wrong two-factor codes now lock the account
  like wrong passwords, and starting a new two-factor setup no longer switches the current one off.
- Search and the filter of the track list ignore letter case in every alphabet ("кино" finds
  "Кино"), and accents in the names of artists and albums ("bjork" finds "Björk"). Smart playlist rules ignore the case
  of accented and Cyrillic letters too.
- Smart playlists ranked by listening only look at the libraries of their profile.
- An artist page only counts the tracks and albums of its library.
- Two profiles sharing the same folder no longer mix their liked tracks and playlists.
- Saving the queue no longer fails after switching from one profile to another.
- Moving or renaming files never overwrites a file that already exists, and a "/" in a tag no
  longer creates an extra folder.
- Undoing a batch tag edit restores the exact previous values. A batch that runs next to another
  one keeps its own report.
- Pictures, podcast lists and settings files over 2 MB are accepted, up to the limit shown.
- Import and export: settings that belong to the machine (folders, port, sound card) are left out,
  and an imported profile belongs to the account that imports it. A failed import changes nothing.
- Lyrics files (.lrc) and M3U playlists in old encodings show their accents and Cyrillic letters.
- Network and AirPlay players: "Play next" adds the track right after the current one instead of at
  the end, unreadable tracks are skipped, the same track twice in a row plays twice, and a player
  that disappears no longer looks as if it were still playing.
- AirPlay: the volume control now sets the volume of the speaker or amplifier itself, which keeps
  its own level when playback starts. Some devices played very quietly and could not be turned up.
- Radios and podcasts: two profiles can listen to a radio at the same time without mixing the
  titles, HLS radios whose key comes from another host play in the browser, and the `feed://`
  links of podcast apps are accepted. Removing a profile also deletes its downloaded episodes.
- Changing the stream of a favorite radio to one that is already a favorite gives a clear message
  instead of an internal error.
- DLNA: some players that could not find the server, or only got the start of a long list, now
  work.
- Amplifiers: play/pause works on Denon and Marantz, and an amplifier that is switched off or
  unplugged is no longer shown as connected.
- One listen refused by ListenBrainz or Last.fm no longer discards the others sent with it.
- Web interface, player: a radio that stops shows an error instead of staying silent, an episode or
  a radio starts again after a long pause, and a long queue is restored in full.
- Web interface, library: during a scan, pages keep their scroll position, selection and open
  groups. A list that could not be loaded says so instead of looking empty.
- Web interface, menus: the arrow keys, Home and End move through an open menu; they used to change
  the volume behind it.
- Web interface: a playlist that no longer exists only shows its "not found" page, without an extra
  error notice.
- Web interface, settings: a change refused by the server is no longer shown as saved.
- Web interface: two open tabs no longer sign each other out, and an expired session leads back to
  the login page.
- Web interface: switching profiles stops the music and reloads the page, so that the queue and
  liked tracks of one profile no longer show up in the other.

## [0.5.19] - 2026-12-25

### Fixed

- Pointing a library to its new folder (a network share mounted under another name) no longer
  fails when some of its files had already been opened from there. Listening history and liked
  tracks follow.
- Library scan progress in the status bar covers the whole library and shows the current file,
  instead of starting again from zero for each folder. A new scan no longer shows the progress of
  the previous one while it starts.

## [0.5.18] - 2026-12-24

### Changed

- CUE albums in DSD now reach the server's sound card as DSD. Each track used to be converted
  to PCM. Tracks still follow each other without a gap, and seeking stays inside the track.
- Radios: AAC+ streams no longer carry the "AAC+ sounds muffled" warning. The audio engine
  decodes them in full, treble included. When a station has several streams, the highest
  bitrate now comes first, AAC+ included.
- Editing the tags of an MP3 keeps its ID3v2 version (2.3 or 2.4) instead of always writing
  2.4. An MP3 without tags gets 2.3, which older players read.
- The server's sound card stays open for a moment after a stop (5 s in exclusive mode, 30 s in
  shared mode), so playback restarts at once. "Release the card while paused" is unchanged.
- karbon-audio 0.3.7.

### Fixed

- DSD playback on the server's sound card: 20 s are now read ahead, so a slow disk or network
  share no longer cuts the sound.
- Tracks of a SACD image played by the server show their title and cover, in the server player
  and on AirPlay devices, instead of the name of the image.
- Raw AC-3 and E-AC-3 files added to the library now have a duration and a bitrate. Files
  scanned by an earlier version are read again once they change on disk.
- Quality labels: DTS and AC-3 tracks show their real bitrate ("DTS 768", "AC3 448") instead of
  "320".

## [0.5.17] - 2026-12-21

### Added

- Russian interface («Русский»), chosen in Settings or from the browser language. Counts
  follow the three Russian plural forms (1 трек, 3 трека, 5 треков, 21 трек) and months take
  the right case in dates. Russia joins the podcast countries. Thanks to @lsnsk for the
  request.

### Changed

- Subsonic API: a song's `path` is now its path inside the library folder
  (`Artist/Album/01.flac`) instead of the file name alone, so apps that browse by folder show
  the real tree. Each CUE track appears in its album folder under its own name.
- Sidebar tiles with a long label use a slightly smaller font so the label fits.

### Fixed

- Adding a selection to a playlist: a refused track no longer fails silently. The first error
  is shown, and when nothing could be added the selection stays for another try.

## [0.5.16] - 2026-12-18

### Added

- Split an album that was merged by mistake (#108): two albums sharing a title and a folder are
  no longer forced together. "Split this album…" in the album menu suggests a split (by artist
  and year) or lets you sort the tracks by hand, and a banner on the album page offers it when
  the split is certain. Undo and "Merge the albums back" are always there, files are never
  modified, and splits survive later scans. Thanks to @pdg-31415.
- The radio station or podcast episode left in the player is back when the page is opened
  again, paused, the episode at the second it was left, under "Resume where I left off"
  (#110). The episode position is saved every 5 seconds, on pause and when the page closes.
  Thanks to @FabiRich.
- Previous tracks in the queue and the mini player (#111): a section above the current track,
  folded by default; click one to go back to it and carry on from there. Thanks to @FabiRich.
- Quality tab and filter: an album is listed at every level where it has tracks and counts only
  those, so "Hi-Res" shows up as soon as one 24-bit track exists; the level page, playback and
  mix only take those tracks.
- Albums available in several qualities are merged into one card, each track listed once. Pick
  the quality on the album page, track by track when hovering a row, or for the current track
  in the status bar, playback carrying on from the same position. Rating and like are shared,
  tracks that exist in one quality only are kept and marked. "Combine the qualities of an
  album" and "Preferred quality" in Settings › General; small quality badges under the name in
  album lists; Hi-Res in gold, DSD in purple.
- Filters on detail pages: a Filters button on genre, period, composer, mix and quality level
  pages and on playlists (Liked and Recent included), with the same panel as the lists minus
  the page's own axis. Years can be picked one by one alongside decades, and "Untagged" is a
  checkbox under the genre list.
- VLC `.xspf` playlists can be imported like `.m3u`, in order, matching tracks even from
  another drive (#116). Playlists found while scanning a folder are announced once, then
  offered in a window with the share of matched tracks ("Playlists found" in the Manage menu).
  Thanks to @flowirin.
- Library tabs can be reordered without the sidebar tiles: in Settings › Appearance, or by
  right-clicking a tab in the top bar. The Artists page tabs now look like the library tabs.
- A collapsed sidebar with nothing to show hides itself and the content takes the full width;
  the top button brings it back.
- "Select" is always the last toolbar button; "Select all" and "Deselect all" live in the
  bottom selection bar, shown as soon as selection starts. Track and album sorts are
  tie-broken for a stable order.

### Fixed

- Shuffle really shuffles the queue: "Up next" shows what will play, Previous goes back to the
  track just heard, and the original order returns when shuffle is turned off.
- A track added or removed right after the current one is no longer mixed up with the one
  already loading.
- MP3 tags (#112): an empty ID3v1 block no longer gives the "Blues" genre, an APE block is no
  longer taken for an ID3v1 one, and the year is read from day-first dates such as 23/08/2019.
  Thanks to @pdg-31415.
- "All artists" lists every artist again, including those without an album of their own; an
  artist page opened with a quality or format filter no longer hides all its albums.
- A playlist with no track in the library is no longer created empty; an imported playlist
  takes the name of its file, and files sharing a folder and a name in different albums are
  told apart.
- karbon-audio 0.3.6.

## [0.5.15] - 2026-12-15

### Added

- Albums in a single file with a CUE sheet (#105): an album ripped to one FLAC, Opus, WAV, MP3
  or DSD file is now listed and played track by track. The sheet can be a `.cue` file next to
  the audio or embedded in its tags. Each track has its own title, artist and duration, and
  works in playlists, favorites and play counts. Browsers, apps, Subsonic clients, DLNA devices
  and downloads receive only the passage of the track, as FLAC, with no further loss. The
  original file is never cut nor modified: its tags and its name cannot be changed from the
  tracks. A corrected, added or removed sheet is picked up by the next scan. Albums already in
  the library are split by the next automatic or manual scan, without reading everything again:
  their tracks take their place in playlists and keep their rating and likes. Exported `.m3u`
  and `.m3u8` playlists point to the passage of each track (start and end times for VLC), and
  RustMusic finds the same tracks when importing them. Thanks to @pdg-31415 for the idea.

## [0.5.14] - 2026-12-15

### Added

- Clear button in every search field (#106): the search box at the top shows an "X" as soon as
  it contains text, and the cursor stays there for a new search. The fields that had none get it
  too: genres in the Filters panel, cover search, track columns and online tag search. Thanks to
  @pdg-31415.
- "See all" on the discography of an artist page (#104): the carousel unfolds into a full grid,
  and the choice is kept for the next artists. The carousel stays the default.
- Link from an artist page to the composer page (#104): when the artist is also credited as a
  composer, a "Composer" link with the number of albums appears next to the genres. Thanks to
  @miguelmonfortenicolas.

## [0.5.13] - 2026-12-14

### Changed

- Album sort remembered on artist and composer pages (#104): the sort picked on an artist
  page (Year, Album, Title and its direction) becomes the default for the next artist pages,
  and the Albums tab of a composer page now has a sort (Year, Title, Artist) that carries over
  to other composers. Both are kept apart, so you can keep years for pop and titles for
  classical. Undated albums stay at the end in both directions. Thanks to
  @miguelmonfortenicolas.

## [0.5.12] - 2026-12-13

### Added

- Track list display options: on album and artist pages, a "⋯" button replaces "Artwork"
  and opens a menu with the list density (Compact, Standard or Spacious), each shown as a
  small preview, and the artwork switch. Density changes the row height and, on the artist
  page, the gap between albums; it is remembered and applies to every track list grouped by
  album (album, artist, track, genre and playlist pages).
- Wide screens (#25): track lists grouped by album (album, artist, track, genre, decade,
  quality, composer, mix and playlist pages) switch to three columns once the content is
  1,700 px wide, still read top to bottom. The track page then shows Audio, Tags and the
  album, artist and file cards side by side. Big page titles and podcast episode titles and
  summaries keep a readable line length. Thanks to @miguelmonfortenicolas.

## [0.5.11] - 2026-12-11

### Added

- Settings: collapse everything in one click. Next to "Reset", a button collapses every
  section of the page, then expands them again. It shows as soon as a page has at least two
  collapsible sections.
- Top search bar (#88): centered by default, with the arrows on the left and the buttons on
  the right each keeping their room; on narrow windows the search bar shrinks first.
  Settings → Appearance → Shown buttons, "Search bar": Centered or Left aligned, as before.
  Thanks to @Neo-Hamilton.
- Default home (#87): new "Full rows" layout, one block per row, each spanning the whole
  width; it is now the starting layout and the one the "Default" button restores. "Balanced"
  is still available under Customize, and a layout you already saved is left as is.
  Thanks to @Neo-Hamilton.
- Player like button (#90): it joins the central controls, left of Shuffle, so both sides
  of the Play button are balanced. A liked track now shows the track's colour instead of a
  fixed pink, in the mini player too. Thanks to @Neo-Hamilton.
- Library pages (#86): Genres and Quality, and the album and artist grids of a genre,
  decade or quality page, now use the same card grid as Albums and Artists, so equal widths
  show the same number of columns; the Genres search field matches the other pages. The
  "Filter N…" hint counts what is left once filters are applied. Albums and Artists offer
  "Random mix" in the header. Thanks to @Neo-Hamilton.
- Sidebar button (#89): "Collapse / expand the sidebar" can now be hidden while the sidebar
  is collapsed too. Hidden from the top bar, it moves into the sidebar: a "Collapse the
  sidebar" entry in the "⋯" menu (next to File / Folder, or next to the library selector)
  when expanded, and a button at the top of the column when collapsed. With no "⋯" menu
  available, it comes back to the top bar. Thanks to @Neo-Hamilton.
- Lyrics panel (#91): the badges now say what is synced, "Line synced" or "Word synced".
  The Word synced / Line synced choice and the actions (Save, Download as text, Print,
  Search again) move into a "⋯" menu, leaving room for the title and the source. When no
  lyrics are found, the large "Search again" button stays in the middle.
  Thanks to @Neo-Hamilton.
- Now Playing pane (#93, #94): the player on the left and the queue and lyrics panel share
  one seamless background: the blurred interface by default, or the blurred cover. The two
  panes slide in towards each other with no seam; the shadow only shows on the panel alone,
  with the player hidden. A fade animation is also available. Background and animation can
  be set from the panel (icon next to "Hide the player") or in Settings → Appearance →
  Player, which also keeps the choice between the player on the left and the blurred
  background alone. On narrow windows the file size is dropped first from the audio line.
  Thanks to @Neo-Hamilton.
- Settings shortcut (#92): Ctrl+, (⌘+, on macOS) opens the settings, and can be changed in
  Settings → Shortcuts. Thanks to @Neo-Hamilton.

### Fixed

- Queue header (#96): the track count now covers what is left to play, the current track
  included, and goes down as the queue plays. It also shows the remaining time, minus the
  part of the current track already heard. Thanks to @Neo-Hamilton.
- Search and apostrophes (#95): typing D'Angelo also finds D’Angelo written with a
  typographic apostrophe, and the other way round, in the global search, the Artists and
  Albums pages, the Tracks tab and composers. Names still show exactly as tagged.
  Thanks to @Neo-Hamilton.

## [0.5.10] - 2026-12-10

### Added

- Queue and Lyrics: a Now Playing pane takes the left of the screen instead of the blurred
  background alone (#81). Large cover, title, then artist (in the cover's colour), album and
  year as links, the player controls in the same order, progress, volume and the audio
  quality strip. It slides in from the left as the panel slides in from the right; a click in
  the empty space closes both, like the blurred background. The panels then start straight
  at their content, without the Now Playing card. A button in the panel header shows or
  hides it (kept per profile); below 1,024 px wide there is no room, and the blurred
  background stays.
- Queue and Lyrics are now the two tabs of one panel (#71): same width, same blurred
  album background, a centred Queue | Lyrics switcher at the top to go from one to the
  other without closing, and the close button beside it. Each tab has its own tool row
  (icon in a rounded square, title, then its tools: Clear for the queue; translation, word
  by word, save, download, print and search again for the lyrics). The player's Queue and
  Lyrics buttons open the right tab. "Play queue" becomes "Queue"; the pause button of the
  queue header is gone (the player already has one), and the Now Playing cover no longer
  zooms on hover.
- Lyrics: word-by-word timings from LRCLIB for lyrics read from the files (tags or `.lrc`)
  that have none (#70). The file's lines show at once; LRCLIB is asked once per track,
  in the background, and only words of the same song are kept (at least 60 % of the
  file's lines found in LRCLIB's). The Words / Lines toggle then appears, the badge says
  LRCLIB for the words and the file for the lines, and the save button writes only the
  `.lyricsfile.yaml` next to the existing lyrics. With automatic saving on and a format
  that keeps words, it is written by itself. "Search again" asks LRCLIB anew.
- Settings › General › Lyrics: "Synced lyrics only". Text without timestamps is neither
  shown nor offered for saving; the panel says why.
- `POST /api/tags/lyrics/words`: word-by-word timings from LRCLIB for lyrics read from the
  files; `GET /api/tags/lyrics` carries `words_online` and `words_lookup`.
- Search: recent searches (#80). With the field empty, the search shows the last tracks,
  albums, artists, composers and playlists actually opened from it (not the typed text),
  with their cover or portrait, and links to the artist, album and year. A cross removes
  one, "Clear all" empties the list; arrows browse, Enter opens, Delete removes. Settings ›
  Appearance › Search: how many to keep (off, 5, 10 or 20; "Off" clears the history) and
  the layout (list, or a row of tiles). The history belongs to the profile.
- Search: track and album suggestions link to their artist, album and year.
- `GET /api/libraries/search`: tracks and albums carry `artist_id`, `artist`, `album_id`,
  `album` and `year`. A profile setting can now hold 8,192 characters (2,048 before).
- Player: a pencil appears next to a track without artist or album ("Unknown Artist",
  "Unknown") for administrators. It opens a window with the fields already filled from the
  file and folder names ("Midnight Oil\1997 - 20.000 Watt R.S.L\04 - White Skin Black
  Heart.mp3" gives artist, year, album, track 4 and title). The other incomplete tracks of
  the same folder can be fixed at the same time: they get the artist, album, year and genre,
  and each keeps the title and number of its own file name. "Open the folder in the
  workshop" hands everything to the tag workshop.
- Tag workshop: empty cells show in green italics what the file name and its folders
  suggest; Enter accepts it. "Complete from file names" (Tags menu, and a line of the points
  to check) fills every empty cell at once, with undo. The library root folders are never
  taken for an artist.
- Genres: the search becomes a list. Typing shows the matching genres with their covers,
  tracks and albums; clicking one adds it as a pill in the field and the list stays open to
  pick more (arrow keys and Enter work too). Enter without a choice filters on the text as
  before.
- Genres: a Filters panel replaces the "Main" and "Untagged" chips. A slider hides small
  genres (1 to 1,000 tracks, stopping at the largest genre) and names the ones it hides;
  decades as chips, quality as the five cards of the Quality tab (DSD, Hi-Res, CD, High
  quality, Standard), the formats present (FLAC, MP3…), and "Only albums without a genre".
  The number of genres kept updates live and the green button applies; applied filters
  show as pills that can be removed one by one. Decades, quality and formats narrow the
  tracks, not just the list: with "1960s", each card counts only its albums and tracks of
  the sixties and shows their covers and artists, and the genre's page opens filtered the
  same way (pills to remove each filter, "Show the whole genre"). Filters live in the
  address, so they survive going back. `GET /genres` gives each genre's `decades`,
  `tiers`, `formats` and `combos`, and accepts `decades`, `tiers` and `formats` to count
  only the matching tracks.
- The same Filters panel in Albums, Tracks, Artists and Years, adapted to each view, in
  place of the Genre / Year / Quality menus and the filter chips. Albums: no cover and no
  genre as two switches on top, genres as a checklist with a search, decades, type (album,
  single, EP, compilation), quality, formats. Tracks: genres,
  decades, quality, formats, favorites, no cover, no genre ("Lossless" goes: the quality
  cards cover it). Artists: a slider hides small artists (in albums), then the genres,
  decades, quality and formats of their tracks, and no portrait; an artist's page opens
  filtered the same way (pills, "Show the whole artist"). Years: genres, quality, formats,
  and a decade or year page keeps them. Each choice shows its count and the number kept
  updates live. Filters live in the address (older links with `?genre=`, `?annee=` still
  work). `GET /tracks` accepts `genres`, `decades`, `tiers`, `formats` and `untagged`;
  `GET /tracks/facets` and `GET /artists/facets` give the panels their counts.
- Home section subtitles can be hidden: the line next to the title of the For you,
  Decades, Your mixes and Playlists sections. In Customize, a button in each of these
  blocks' size bar hides or shows them all; the same setting is in Appearance → Shown
  buttons → Home ("Section subtitles").
- `rustmusic-server reset-password <user or e-mail>`: sets a temporary password to change
  at the next sign-in, unlocks the account and signs out its devices, for when the reset
  e-mail cannot arrive. Without an argument it lists the accounts. Works while the server
  runs, and in Docker through `docker exec`.

### Changed

- Artists: All artists, Album artists and Composers become large title tabs above the
  toolbar (the active one bright with its count in green, the others dimmed), in place of
  the framed switch with icons.
- Player: the play button sits in the middle of the progress bar, whatever buttons are
  shown on each side.
- Server sound card: a pause longer than 15 s releases the output (other applications get
  the card back, even in exclusive mode, and the DAC can sleep). A shorter pause resumes
  instantly as before; after a long one, the output reopens and playback goes on from the
  position heard. Settings › Server output › Output mode: "Release the card while paused"
  (never, 5 s, 15 s, 30 s, 1 min or 5 min). Engine: karbon-audio 0.3.5.

## [0.5.9] - 2026-12-09

### Added

- Lyrics panel: download the lyrics as a text file (`Artist - Title.txt`, without
  timestamps) and print them. Before printing, a window sets the text size, alignment,
  one or two columns, and whether to show the title and artist, the album and year, and
  the cover, with a preview of the page. The choices are kept for the next time.
- Artist portrait, album cover and track cover on detail pages: a magnifier on hover, and
  the full-screen view now zooms (mouse wheel around the pointer, pinch, double-click,
  − / + / fit buttons, + - 0 keys) and pans by dragging. The player cover gets the same
  viewer.
- Artist page: the first and last release years open their page in Years, and a "…" next
  to them lists the decades and every release year of the artist, each leading to its page.
- Home, "Now playing" / last played card: the artist, album and year under the title open
  their pages.

### Fixed

- Artist page: clicking an album in the Discography opens the album page; it only unfolded
  the album further down in "All tracks", which looked like nothing happened.
- Play count: a track now counts as played once it reaches the threshold chosen in
  Playback → "Count a track as played", even if it is skipped afterwards (it only counted
  when played to the very end). Open statistics pages update after each counted play.
- ListenBrainz and Last.fm keep their own rule (half the track or 4 minutes), as the
  setting says; they followed the play count threshold.
- Lyrics: the badge names the file actually read, `.lyricsfile.yaml` for word-by-word
  lyrics, instead of always saying ".lrc file" (`GET /tags/lyrics` gives `lines_file` and
  `words_file`). The mini player does the same.

## [0.5.8] - 2026-12-08

### Added

- Library, Mix tab: a list view next to the grid, with the usual grid / list switch. Each mix
  becomes a row (covers of today's draw, name, main artists, track count and duration, actions).
- A page for each mix, like the genre and period pages: clicking a mix (Mix tab or home page)
  opens it instead of playing it, and the ▶ button on its cover still plays it. It shows
  today's draw (covers, track, album and artist counts, duration, years covered), what the draw
  is made of (main genres, eras and quality, with links to the genre and decade pages), play,
  shuffle, new draw and the mix actions, then its tracks in draw order, its albums or its
  artists.
- A page for each quality level and each of its groups (24/96, DSD64, MP3 320…): the tiles
  and chips of the Quality tab open it instead of the filtered Albums. Covers and level
  badge, album, track and artist counts, duration, size and years covered; what the level
  is made of (its groups, file formats, main genres, eras); play all, shuffle and the
  level's mix; then its albums, tracks or artists. New `POST /api/libraries/{id}/album-tracks`
  route returning every track of a list of albums.
- Library, Years and Mix tabs: the "Select" button. In Years it ticks albums; in Mix it ticks
  whole mixes, bringing the tracks of today's draw.
- The same Genre / Year / Quality filters everywhere, as drop-down lists. The Year list groups
  the years under their decade, and a whole decade can be picked ("1990s"). The Quality list
  offers the levels of the Quality tab (DSD, Hi-Res, CD quality, High quality, Standard,
  Unknown). Albums and Tracks get all three; the genre, period, quality, mix and composer pages
  get the ones that are not already their subject (no genre filter on a genre page). On those
  pages the filters narrow the albums, tracks and artists at once. `GET /api/libraries/{id}/tracks`
  (and `/tracks/letters`) accepts `tier` (a quality level) and `year_from` / `year_to`.

- Settings → Appearance → Shown buttons: a row for the expanded sidebar (File · Folder buttons,
  the footer, and its settings, folders and rescan buttons) next to the collapsed one, which
  gains its rescan and profile buttons. The top bar row now covers every button: search, sleep
  timer, what's new and light / dark join it. Each row stays editable whatever the sidebar's
  state; the current one is marked. The profile button stays (it leads to the settings), and
  the button that expands the sidebar stays while it is collapsed.

### Changed

- Albums and Tracks: the Hi-Res button gives way to the Quality list (Hi-Res is one of its
  levels). Tracks keeps its Lossless button.
- The sleep timer, what's new and light / dark buttons move from Settings → General to
  Appearance → Shown buttons, and "File and Folder buttons" from the Sidebar group to the
  expanded sidebar row; the choices already made are kept.
- Settings: the row of library sections (Home, Tracks, Artists…) stays at the top, as on
  every other page, so leaving the settings takes one click.

## [0.5.7] - 2026-12-08

### Fixed

- Memory use: each SQLite connection kept its own copy of the database in a 64 MB cache, so
  with ten connections a 70 MB library database could hold more than 600 MB once browsed.
  The database is now read through memory mapping (pages shared by every connection in the
  system's disk cache, released under memory pressure), with an 8 MB cache per connection
  for writes. On Linux, the allocator keeps two arenas instead of one per thread
  (`MALLOC_ARENA_MAX` still overrides it). Measured on a 10,000-track library under Docker,
  after the same browsing: 312 MB before, about 30 MB after, with unchanged response times.

## [0.5.6] - 2026-12-07

### Changed

- Home page laid out in a grid, as in RustMusic 0.5.3: in "Customize", each block is dragged
  beside another (or above / below a full-width one) or into a free space, takes a size
  S, M, L or XL, and its width and height follow handles on its edges (double-click: back to
  automatic height). Three ready-made layouts (Balanced, Dashboard, Clean), hidden blocks
  brought back from the bar, undo and redo. Each block changes presentation with its width
  (compact rows, fixed grid or a full row of covers), and "Recently played" becomes a list
  of albums.
- The "…" menu of the playlists follows RustMusic 0.5: all playlists, organize the sidebar,
  switches for "Liked tracks" and "Recently played", and the display settings. Importing an
  M3U stays on the Playlists page, pinned albums and artists in Appearance. The "…" menus of
  the library and of "File · Folder" follow it too: tab placement drawn in three small
  diagrams, then "Edit tiles" (or the tabs with switches when they sit at the top), hide
  File and Folder, tag audit and display settings.

### Fixed

- The RustMusic mobile and desktop apps could no longer sign in once their session had
  expired ("Access denied"): they kept the CSRF cookie set by the server and sent it back
  with the sign-in, without the header a browser adds, so the request was refused before
  the password was even checked. Every response to an app now clears that cookie; browsers
  keep the same protection.
- Docker: the server secret is now kept in `/data`, next to the database. It stayed inside
  the container, so every image update created a new one, which signed everyone out and
  cancelled the pairing of the mobile apps. Installs whose `DB_NAME` points elsewhere
  (systemd, Windows service) take their current secret along, without signing anyone out.
- The settings footer, About and the installation screen showed version 0.5.0 until a check
  for updates: the web interface now takes its version from the server's at build time.

## [0.5.5] - 2026-12-07

### Added

- "Quality" tab (hidden by default, after "Years"), as in RustMusic: albums sorted by level
  (DSD, Hi-Res, CD, High quality, Standard) with the same rules as the client (an album
  takes the level of its weakest track, "mixed" when its tracks differ), then grouped by
  resolution (24/96, 16/44.1…), lossless format or lossy bitrate. Grid or list view, level
  chips, a 100-track mix per level or group on hover, and a click opens Albums filtered on
  that level (removable filter). New endpoint `POST /api/libraries/{id}/mix/albums`.
- Edit mode for the sidebar tiles ("Edit tiles" in the "…" menus), like a phone home
  screen: the tiles wobble, move by dragging (mouse or finger), hide with "−" and come back
  from the tray with "+". With the keyboard, the arrow keys move a tile and Delete hides
  it. The chosen order is also used by the tab row at the top. Home stays first.
- Lyrics from LRCLIB can be saved next to the audio file (#60): a "Save lyrics" button in
  the lyrics panel, and an automatic save option (off by default) in Settings > General.
  The format is a choice: `.lrc` (line by line, read by every player), `.lyricsfile.yaml`
  (word by word, `.lrc` when LRCLIB has no word timings) or both. An existing file is never
  replaced.
- Word-by-word lyrics (Lyricsfile, the LRCLIB format): the word being sung lights up in the
  accent colour with a slight bounce, with a button to switch back to line by line. Read
  from LRCLIB and from a `Title.lyricsfile.yaml` next to the track (written by LRCGET, for
  instance), which also moves with the track like the `.lrc`.
- Customizable home page, as in RustMusic 0.5.1: a "Customize" button lets each profile
  hide, show again or move every block (resume, for you, your mixes, decades, playlists,
  genres, recently added, recently played). Blocks added later take their default place
  in a customized order.
- Player: the genre follows the year ("2012 · Rock") and opens its page, like the year (#61).
- Play button on hover on playlist cards (home and Playlists page) and on "Recently added"
  albums, like the other cards (#61).
- Appearance › Shown buttons: hide the buttons you don't use, zone by zone (home: Customize,
  Add music; top bar: collapse the sidebar, Back / Forward, mini player; collapsed sidebar:
  switch library, synced folders; player: Like, Queue, Lyrics, Add to playlist) (#61).
- Player: an "Add to playlist" button, without going through the track menu (#61).
- Artists: an "Album artists" view next to "All artists" and "Composers", a shorter list of
  the artists who carry an album; the last choice is kept (#61).

### Changed

- Profile avatars are round on the profile screens too, like everywhere else: a round photo
  no longer leaves corners (#61).
- During an import or a rescan, the track count of the library in the sidebar and the
  home page figures go up every few seconds instead of waiting for the end.

### Fixed

- Error messages in every language (#63): two server error codes had no translation and
  showed in French, and a test now fails as soon as a code sent by the server lacks a
  translation in one of the languages. A refusal without a code shows a translated title
  followed by the server's detail, instead of French text alone. A failure on the server
  says that the operation failed, instead of "the server is not responding".
- A section unchecked in the library tabs no longer shows up in the tabs while you visit it
  (a click on the year in the player opened Years and added its tab) (#61).
- Collapsed sidebar: the dot on the rescan button only lights up during a scan (#61).

## [0.5.4] - 2026-12-04

### Added

- Radios on the server sound card: with the "Server sound card" output chosen, a station
  plays there. The server fetches the stream (public addresses only), shows the station
  and the title it announces (ICY, or the tags of an Ogg stream as they are heard), and
  keeps the profile history as in the browser.
- Output settings: what the chosen output accepts without conversion (exclusive rates and
  bit depths, DSD over DoP, system mixer format), probed without playing anything.
- Replay Gain "Smart" mode: album gain when a whole album is played, track gain otherwise.
- Server player panel: the processing chain of the track heard (DSD to PCM, downmix,
  resampling, Replay Gain) in the format badge tooltip, with a DSD→PCM or DSP badge.

### Changed

- AirPlay now goes through karbon-audio's AirPlay output and player: tracks follow each
  other without a gap, pause, seek and volume act at once, the position includes the
  device latency, and DSD or multichannel files are converted. The server's own AirPlay
  sender (RTSP, ALAC, encryption) is removed. Radios now play on AirPlay devices too: the
  server reads the stream and sends it, and the device shows the station and the title.
- Audio engine karbon-audio 0.3.4: playback resumes on its own after the output is lost
  (DAC unplugged), on the same output if it returns, otherwise the default one; mono on a
  stereo card and stereo on an 8-channel HDMI output stay bit-perfect; more tolerant WAV
  files and IMA/Microsoft ADPCM; MP3 duration estimated without a Xing header; transient
  read errors resume at the exact sample.
- First-run sound card settings (resampler quality, buffers, preload) now match the
  machine: lighter on a small NAS or a virtual machine.

## [0.5.3] - 2026-12-03

### Fixed

- Settings: the browser no longer fills the settings search field with the saved login,
  which hid every setting (the "Online listening" page looked empty). When a search finds
  nothing, a button now clears it.

## [0.5.2] - 2026-12-02

### Changed

- Audio engine karbon-audio 0.2.3: in exclusive mode on Windows, USB DACs whose driver
  rejects the standard format description (speaker layout) are now opened with the
  description they accept, instead of falling back to shared mode or, for DSD, refusing DoP.
- Server player panel: hovering the format badge shows the container actually sent to the
  sound card (S24_3LE, S32_LE…) and what the driver imposed.

## [0.5.1] - 2026-12-02

### Added

- Packages for every platform: `.deb` (Debian, Ubuntu, Raspberry Pi OS), `.rpm` (Fedora,
  RHEL, openSUSE) and Arch packages that install a systemd service, an `.AppImage` for any
  Linux, `.dmg` images for Apple Silicon and Intel Macs, and a Windows installer.
- Profile avatars can be an icon (headphones, vinyl, microphone…) as well as an initial or
  an image, with new "Who's listening?" and profile pages.
- First library import: a progress screen replaces the empty list, and the home page
  follows the first scan.

### Changed

- Install wizard: a "your server is ready" screen stays until you open the app, the first
  library scan starts on its own, and the profile and library names are pre-filled.
- Home page: once the library is ready, a "play at random" banner instead of "add music".
- Background tasks (covers, artist pictures, artist check) show a spinner and their progress
  in the library menu and in the status bar. The library sections default to the left bar.
- The logo follows the accent colour.

### Fixed

- Favourites (hearts) now show everywhere: in song lists of the Subsonic API (`starred`,
  so Symfonium, DSub and others see them), in the "Favourite" field of smart playlists and
  in the `favorite` field of the app API. Existing favourites are picked up on upgrade.
- Library statistics no longer fail (error 500) on an empty library.
- Artist picture thumbnails are written again (their folders were never created).
- Install wizard: no more flash back to step 1 at the end.

### Release

- Both macOS builds (Apple Silicon and Intel) run on one runner, so a missing macOS runner
  no longer blocks the whole release. Pull requests and pushes are checked on Linux and
  Windows; macOS runs weekly and on demand.

## [0.5.0] - 2026-12-01

First public release. RustMusic Server brings the features of the RustMusic 0.5 desktop
app to a headless, self-hosted server with an embedded web client: one binary for
Windows, macOS, Linux and ARM (NAS, Raspberry Pi), or a multi-architecture Docker image.
The version number follows the desktop app it grows out of.

### Highlights

- **In-house audio engine** ([karbon-audio](https://github.com/larevuegeek/karbon-audio)),
  pure Rust, no FFmpeg: FLAC, ALAC, APE, WavPack, TTA, WAV/AIFF, MP3, AAC/HE-AAC, Vorbis,
  Opus, Musepack, WMA, AC-3/E-AC-3, DTS and DTS-HD MA, DSF/DFF/DST and **SACD ISO**
  images, indexed track by track (the stereo area, or the multichannel one on discs
  without a stereo area).
- **Bit-perfect playback on the server**: sound card or USB DAC driven from the web UI
  (WASAPI exclusive, ALSA, CoreAudio), native DoP or DSD → PCM, gapless, ReplayGain,
  parametric equalizer (Equalizer APO / AutoEQ presets), multichannel folded down to
  stereo (ITU-R BS.775) when the output can't take it.
- **Lossless streaming to browsers and apps** with on-the-fly format negotiation: files
  are sent untouched when the client can play them (with `Range` support), otherwise
  transcoded to FLAC, then WAVE, then AAC; clients declare their codecs
  (`X-RustMusic-Codecs`) and channel limit (multichannel folded down to stereo), and an
  AAC mode (32–320 kbit/s) saves mobile data.
- **Network playback**: built-in DLNA/UPnP media server (shared libraries selectable),
  control of UPnP/DLNA renderers, Sonos and AirPlay speakers, and amplifier remote
  control (Denon/Marantz, Yamaha, Onkyo: volume, input, artwork).
- **Subsonic-compatible API** (1.16.1 with OpenSubsonic extensions) for existing mobile
  apps (Symfonium, DSub, play:Sub, Substreamer, Feishin…), with per-profile, revocable
  app passwords and AAC at the bitrate the app asks for.
- **RustMusic apps**: mDNS discovery (`_rustmusic._tcp`), QR code / short code pairing,
  per-device sessions with rotating refresh tokens, offline downloads (original, FLAC or
  AAC) served from a size-capped **transcode cache**, documented API (`/api/docs`,
  OpenAPI).

### Added

#### Installation and accounts

- Install wizard protected by a one-time installation code printed in the server logs:
  admin account and first library.
- Login by username or email, lockout after 5 failed attempts, password reset by email,
  login history with IP and browser, per-device sessions revocable one by one.
- Two-factor authentication (TOTP) with QR code.
- User administration: creation, email invitations, roles, deactivation, forced
  password change; SMTP settings with a test email.
- Listening profiles per account (avatar, colour), each with its own libraries,
  playlists, favourites and history.

#### Libraries

- Multiple libraries with several folders each, default library, relocation of a
  library root after a disk or share change.
- Fast incremental parallel scan with live progress, automatic rescan when folders
  change (filesystem watcher) and periodic rescan for network shares, prefetch from
  slow NAS shares during local playback.
- Views for tracks, albums, artists (portraits, discography, "appears on", similar
  artists), composers, genres, years and folders; instant search (Ctrl K); A–Z
  navigation; pinned albums and artists; half-star ratings; play counts.
- Multiple-artist splitting rules ("A feat. B", "A & B").
- Library audit (unreadable files, missing tags, duplicates) and statistics.
- Covers from embedded art, `cover.jpg`/`folder.jpg`, Deezer or upload, with cached
  thumbnails and blurred backgrounds; metadata lookup via Deezer and MusicBrainz
  (no account needed).

#### Tags

- Tag reading and writing for most formats (SACD images are read-only), single track
  or batch, in a spreadsheet-like tag editor (administrators only, since files are
  shared).
- Batch rename and file organisation from a pattern, with preview.
- Tag cleanup, and a journal of batch operations with **undo**.

#### Playback

- Web player with gapless playback, audio chain display (format, bit depth, sample rate,
  transcoded or not), Media Session integration (media keys, lock screen), sleep timer,
  queue with shuffle and repeat, recently played and liked tracks.
- Synced lyrics from `.lrc` files, tags or LRCLIB, scrolling lyrics panel, translated
  lyrics from side files (`Title.en.lrc`).
- Local output settings: device, exclusive mode, DoP, decoding quality, ReplayGain,
  gapless, equalizer.

#### Playlists and discovery

- Playlists: create, rename, reorder, pin; M3U import and export; automatic export to
  a folder.
- Smart playlists: dozens of fields plus any tag, nested AND/OR groups, limit and sort,
  live count, and ready-made recipes.
- Home page with resume, recently played and added, daily and genre mixes, listening
  statistics.

#### Online features (optional, off by default)

- Podcasts: search (Apple Podcasts directory), top charts, subscriptions, episodes,
  position and speed, chapters, downloads, OPML import and export.
- Internet radios: Radio Browser directory, favourites, now playing titles, history,
  stream choice, HLS streams in the browser.
- Scrobbling to Last.fm and ListenBrainz, per user.

#### Administration

- Database backups (hot copy, download, restore on next start), export and import of
  settings and playlists.
- Transcode cache settings (folder, size limit, concurrent conversions) and purge.
- Server name, public address, online features toggle, log viewer, server reset.
- Update check against GitHub releases, with release notes shown as "What's new".

#### Web interface

- Dark, light and high-contrast themes; French, English, Spanish, German and Italian.
- Installable PWA with a compact mini-player, mobile-friendly layout, keyboard
  shortcuts, background tasks panel with cancellation.

#### Deployment

- Single binary with the web UI embedded; Windows service and systemd unit.
- Its own data folder (`com.larevuegeek.rustmusic-server`), separate from RustMusic
  Desktop's: both can run on the same machine without sharing covers, backups or podcasts.
- Multi-architecture Docker image (amd64, arm64) on GHCR with `PUID`/`PGID`, health
  check, host-network compose file for DLNA, mDNS and network players, Unraid
  template, and guides for Synology, Unraid, TrueNAS, QNAP, OpenMediaVault and
  Raspberry Pi.
- Remote access guide (Tailscale, Cloudflare Tunnel, HTTPS reverse proxy with
  `TRUSTED_PROXIES`).

[Unreleased]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.21...HEAD
[0.5.21]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.20...v0.5.21
[0.5.20]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.19...v0.5.20
[0.5.19]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.18...v0.5.19
[0.5.18]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.17...v0.5.18
[0.5.17]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.16...v0.5.17
[0.5.16]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.15...v0.5.16
[0.5.15]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.14...v0.5.15
[0.5.14]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.13...v0.5.14
[0.5.13]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.12...v0.5.13
[0.5.12]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.11...v0.5.12
[0.5.11]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.10...v0.5.11
[0.5.10]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.9...v0.5.10
[0.5.9]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.8...v0.5.9
[0.5.8]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.7...v0.5.8
[0.5.7]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.6...v0.5.7
[0.5.6]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.5...v0.5.6
[0.5.5]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.4...v0.5.5
[0.5.4]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.3...v0.5.4
[0.5.3]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.2...v0.5.3
[0.5.2]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/larevuegeek/rustmusic-server/releases/tag/v0.5.0
