## Changes from Modrinth App

- No ads, analytics, news feed or Modrinth Hosting.
- Signing in with a Modrinth account is optional.
- Offline accounts.
- Linux builds: an AppImage that updates itself, a deb and an rpm.
- Optional automatic updates and a version picker.
- Portable Windows zip. A `portable` file next to `Crakrinth.exe` keeps the data, the settings and the browser profile in `data`. One empty folder, `%APPDATA%\Crakrinth`, can still appear.
- Smaller and faster build: the built interface is 12 MB instead of 23 MB, Sentry is gone, and pages load when you open them.
- Imported instances install the Minecraft files they miss before the first launch.
- A Mojang login limit (HTTP 429) shows a clear message. Signed in accounts still launch, and no new login request goes out until the wait is over.
- Import instances, accounts and settings from Modrinth App. Import instances from Crystal Launcher (new, still being tested).
- Optimised Java reuses the Java of Modrinth App.
- CurseForge as a second source of mods, next to Modrinth, with a switch in Discover, source badges, dependencies and updates. It needs a free API key from console.curseforge.com, added in Settings.
- Accent color picker.
- Discord status under the Crakrinth name. The friend maker option shows your world or server and can be turned off in Settings.
- Export and import your settings to share them.
- Home, the library and searches no longer stall on slow or missing connections.
