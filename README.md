# Crakrinth

Crakrinth is a modified fork of the [Modrinth App](https://github.com/modrinth/code), based on version 0.17.10 and modified since 2026-11-15. Modrinth and Rinth, Inc. do not make or endorse it.

It is licensed under the GNU General Public License, Version 3 only, like the code it comes from. The upstream copyright and license notices are kept in [apps/app/COPYING.md](apps/app/COPYING.md), [packages/assets/COPYING.md](packages/assets/COPYING.md) and [packages/ui/COPYING.md](packages/ui/COPYING.md). Modrinth branding is not part of this fork.

## Install

Download a file from the [releases page](https://github.com/mocny-gaz/crakrinth/releases).

- Windows: `crakrinth_<version>_x64-setup.exe`.
- Windows, no install: `crakrinth_<version>_x64-portable.zip`. Unzip it anywhere and run `Crakrinth.exe`. Everything the app saves stays in the `data` folder next to it. Download the new zip to update.
- Linux, any distribution: `crakrinth_<version>_amd64.AppImage`. Make it executable with `chmod +x` and run it. Ubuntu 22.04 and newer need `libfuse2` for AppImages (`sudo apt install libfuse2`). The AppImage updates itself.
- Debian and Ubuntu: `crakrinth_<version>_amd64.deb`, installed with `sudo apt install ./crakrinth_<version>_amd64.deb`.
- Fedora and openSUSE: `crakrinth_<version>_x86_64.rpm`, installed with `sudo dnf install ./crakrinth_<version>_x86_64.rpm`.

The deb and rpm do not update themselves. Install the newer package to update.

The data of the app is in `%APPDATA%\Crakrinth` on Windows and in `~/.local/share/Crakrinth` on Linux.

### Linux notes

- WebKitGTK 4.1 is needed (`libwebkit2gtk-4.1`). Every current distribution has it.
- A blank or white window, usually on NVIDIA with Wayland, is fixed by starting the app with `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
- The Discord status needs the normal Discord app. The Flatpak and Snap versions of Discord hide their socket from other apps until you give them access.

## Size and speed

The numbers come from `vite build` of the interface on Linux. Exe size and start time on Windows are not measured yet.

| Change | Result |
| --- | --- |
| The Ace code editor, used only by the removed hosting file editor, is left out | 281 files and 9 MB less |
| The interface build | 23 MB before, 12 MB now |
| Sentry removed, it still sent traces to Modrinth | no reports leave the app |
| Pages load when you open them | script loaded at start 10.4 MB, 9.9 MB after |
| Unused shared interface code is dropped at build time | script loaded at start 8.9 MB |
| Pictures and 3D models that nothing used are no longer copied, the rest is compressed | media 754 KB before, 222 KB now |
| SHA-1 uses the processor's SHA instructions | faster checks of downloads and mod files |
| The GPU and the network service run inside the browser process | 9 processes on the old build, 7 expected |

The Rust release build was already tuned for size: `opt-level = "s"`, `lto`, `strip` and `panic = "abort"`. The Windows installer uses the WebView2 that Windows provides. A probe of the old build counted 9 processes: the app and 8 WebView2 processes (browser, crash handler, GPU, three renderers, network and storage). The flags `--in-process-gpu` and `NetworkServiceInProcess2` each removed one, together 9 to 7. The storage flag did nothing. Microsoft does not support WebView2 flags, so a future version can ignore them and the count goes back up.

## Portable

Put an empty file named `portable` next to `Crakrinth.exe`, or use the portable zip. The settings, database, instances, logs, backups, window position and the WebView2 profile then live in `data` next to the exe. The window position plugin still creates an empty `%APPDATA%\Crakrinth` folder. A portable copy does not update itself, download the new zip.

## Privacy

The app no longer sends analytics. Removed: Sentry, the PostHog hosts, the server play report (it sent the Minecraft name), the download header with game version and loader, the announcement fetch at start, and the playtime upload (it carried the mod version ids and the Modrinth session token). Playtime is still counted on your computer.

What the app still contacts: Modrinth for projects and versions, Mojang and Microsoft for sign in and game files, GitHub for updates, and CurseForge when you use it.

## Network log

For testing only, off by default. Start the app with `CRAKRINTH_NET_LOG=1` and it writes `network.jsonl` in the `launcher_logs` folder, one line per request, cache lookup and web view request such as an image, plus a line for each file taken from another launcher. A line has the host, the path with ids, project names, user names and file names replaced, the names of query keys without their values, the status, sizes, time, retries, the error type and whether the server sent an ETag. It never keeps headers, bodies, tokens, user names or file paths. It will be removed after testing.

## Offline and slow connections

- The window opens without waiting for the network. The checks for Mojang, updates and a signed in Modrinth account run in the background.
- The instance list, the library and the home page read the local database. Project data comes from the cache. Expired data is shown when the network fails, and a lookup waits at most 5 seconds.
- A signed in Microsoft account launches when the network is down or Mojang limits logins (HTTP 429). It uses the saved sign in. Joining online servers needs a valid one.
- Offline accounts never need the network.
- When one lookup gives up on the network, the next lookups for 20 seconds answer from saved data at once. A refresh that failed waits 60 seconds. Version ids and tag lists stay fresh for a day, manifests and teams for 6 hours, projects for an hour.
- Game assets and libraries that Modrinth App, Prism or the official launcher already have are read from their folders, checked against the SHA-1 of the manifest, and not downloaded again.

## Problems

- `Specified class path ... does not exist`: an instance that was imported has no Minecraft files in this app yet. The launch installs them first.
- `429 Too Many Requests` at `/launcher/login`: Mojang limits logins. Wait the time the message gives. The app sends no new login request until then.

## Source

Every installer on the [releases page](https://github.com/mocny-gaz/crakrinth/releases) is built from this repository at its release tag by [crak-release.yml](.github/workflows/crak-release.yml).
