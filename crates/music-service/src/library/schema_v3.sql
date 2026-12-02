-- The store as it was before 086 (schema 3), for the upgrade test.
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE artists(id TEXT PRIMARY KEY, name TEXT NOT NULL, key TEXT NOT NULL,
  albums INTEGER NOT NULL, cover TEXT, starred INTEGER NOT NULL);
CREATE INDEX artists_key ON artists(key);
CREATE TABLE albums(id TEXT PRIMARY KEY, name TEXT NOT NULL, key TEXT NOT NULL,
  skey TEXT NOT NULL, artist TEXT NOT NULL, artist_id TEXT, year INTEGER,
  songs INTEGER NOT NULL, duration INTEGER NOT NULL, cover TEXT,
  starred INTEGER NOT NULL, starred_at INTEGER, play_count INTEGER,
  played INTEGER, created INTEGER, marker TEXT NOT NULL,
  tracks_ok INTEGER NOT NULL DEFAULT 0, seen INTEGER NOT NULL DEFAULT 1, release TEXT);
CREATE INDEX albums_key ON albums(key);
CREATE INDEX albums_artist ON albums(artist_id);
CREATE INDEX albums_created ON albums(created);
CREATE INDEX albums_played ON albums(played);
CREATE TABLE tracks(id TEXT PRIMARY KEY, album_id TEXT, pos INTEGER NOT NULL,
  title TEXT NOT NULL, artist TEXT NOT NULL, artist_id TEXT, album TEXT NOT NULL,
  track INTEGER, disc INTEGER, year INTEGER, duration INTEGER NOT NULL,
  cover TEXT, starred INTEGER NOT NULL, skey TEXT NOT NULL, created INTEGER,
  played INTEGER, play_count INTEGER, starred_at INTEGER);
CREATE INDEX tracks_album ON tracks(album_id);
CREATE INDEX tracks_skey ON tracks(skey);
CREATE INDEX tracks_created ON tracks(created);
CREATE INDEX tracks_played ON tracks(played);
CREATE INDEX tracks_artist ON tracks(artist_id);
CREATE TABLE album_genres(album_id TEXT NOT NULL, genre TEXT NOT NULL,
  PRIMARY KEY(genre, album_id));
CREATE TABLE genres(name TEXT PRIMARY KEY, key TEXT NOT NULL, albums INTEGER NOT NULL,
  songs INTEGER NOT NULL);
CREATE TABLE playlists(id TEXT PRIMARY KEY, name TEXT NOT NULL, key TEXT NOT NULL,
  songs INTEGER NOT NULL, duration INTEGER NOT NULL, cover TEXT, owner TEXT,
  changed TEXT, tracks_ok INTEGER NOT NULL DEFAULT 0);
CREATE TABLE playlist_tracks(playlist_id TEXT NOT NULL, pos INTEGER NOT NULL,
  id TEXT NOT NULL, title TEXT NOT NULL, artist TEXT NOT NULL, artist_id TEXT,
  album TEXT NOT NULL, album_id TEXT, track INTEGER, disc INTEGER, year INTEGER,
  duration INTEGER NOT NULL, cover TEXT, starred INTEGER NOT NULL,
  PRIMARY KEY(playlist_id, pos));
