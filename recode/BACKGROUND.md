# What the app does in the background

This is everything the app does on its own while it is open and you are not clicking. Nothing here pauses when the window is minimised or unfocused, because the app does not watch the window state. Things you start yourself, like imports, installs and downloads, are left out.

## Always running

| What | How often | Network |
| --- | --- | --- |
| Instance folder watcher. Looks at every instance folder and tells the interface when files change | Only when a file changes | No |
| Discord status loop | Wakes every 15 seconds. It does work only while a game runs and Discord is open | No |
| Friends loop | Wakes every second. If it is not connected it tries again every 30 seconds. While connected it sends a ping every 10 seconds | Only when you are signed in to Modrinth |
| Mojang reachability check, which decides whether the sign in warning shows | Every 5 minutes | Yes, to the Mojang and Microsoft login hosts |
| Update check when automatic updates are on | Every 5 minutes | Yes, to GitHub. A found update is downloaded unless the connection is metered |
| Update setting check when automatic updates are off | Every 5 minutes | No |
| Update check on Linux deb and rpm installs, which cannot update themselves | Every 5 minutes | Yes, to GitHub |
| Refresh of expired saved project data, after a screen asked for it | Once per item at a time, and after a failure not again for 60 seconds | Yes, to Modrinth and CurseForge |

## At start only

- Database migrations, recovery of installs that were interrupted, the move of old instance icons and the instance version migration. All local.
- Refresh of the Modrinth sign in. Network, only when you are signed in.
- Clearing the Discord status.

## While a game runs

- Reading the game output into the log files.
- Waiting for the game to exit, then writing the playtime locally.
- Noticing crashes and joined servers.
- Discord status updates.

## Only while a page is open

- Skins page: checks for skin changes every 250 milliseconds and reloads the skins every 5 minutes.

## Only when turned on

- Network log, with `CRAKRINTH_NET_LOG=1`: writes a line per request and flushes the web view requests every 5 seconds.

## Passive

- The single instance lock, so a second start opens the first window.
- The handler for `crakrinth://` links.
- The Tauri event listeners of the interface.
