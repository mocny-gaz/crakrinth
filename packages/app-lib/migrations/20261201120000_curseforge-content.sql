-- Mods installed from CurseForge. The row is keyed by the SHA-1 of the file
-- on disk, so a file keeps its CurseForge identity when it is renamed or
-- disabled, and the same jar shares one row across instances.
CREATE TABLE curseforge_installed_files (
	sha1 TEXT NOT NULL,

	mod_id INTEGER NOT NULL,
	file_id INTEGER NOT NULL,

	slug TEXT,
	name TEXT NOT NULL,
	icon_url TEXT,
	author TEXT,
	website_url TEXT,

	version_name TEXT NOT NULL,
	file_name TEXT NOT NULL,
	file_date TEXT,
	release_type INTEGER NOT NULL DEFAULT 1,

	installed_at INTEGER NOT NULL,

	PRIMARY KEY (sha1)
);

CREATE INDEX curseforge_installed_files_mod_id
	ON curseforge_installed_files (mod_id);

-- Newest compatible file per mod for one game version, loader and channel.
CREATE TABLE curseforge_update_checks (
	mod_id INTEGER NOT NULL,
	game_version TEXT NOT NULL,
	loader TEXT NOT NULL,
	channel TEXT NOT NULL,

	latest_file_id INTEGER,
	checked_at INTEGER NOT NULL,

	PRIMARY KEY (mod_id, game_version, loader, channel)
);

-- Small settings that do not belong to the main settings table, such as the
-- CurseForge API key. Runtime queries, so no offline query data is needed.
CREATE TABLE app_extra_settings (
	key TEXT NOT NULL,
	value TEXT NOT NULL,

	PRIMARY KEY (key)
);
