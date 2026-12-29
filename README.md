# Crakrinth

Crakrinth is a modified fork of the [Modrinth App](https://github.com/modrinth/code), based on version 0.17.10 and modified since 2026-11-15. Modrinth and Rinth, Inc. do not make or endorse it.

It is licensed under the GNU General Public License, Version 3 only, like the code it comes from. The upstream copyright and license notices are kept in [apps/app/COPYING.md](apps/app/COPYING.md), [packages/assets/COPYING.md](packages/assets/COPYING.md) and [packages/ui/COPYING.md](packages/ui/COPYING.md). Modrinth branding is not part of this fork.

## What it changes

- No ads, analytics, news feed or Modrinth Hosting.
- Signing in with a Modrinth account is optional.
- Offline accounts.
- CurseForge as a second source of mods next to Modrinth, with a switch in Discover. It needs a free API key from console.curseforge.com, added in Settings.
- Import instances, accounts and settings from Modrinth App, and instances from Crystal Launcher.
- Export and import your settings to share them.
- Optional automatic updates and a version picker.
- Imported instances install the Minecraft files they miss before the first launch.
- Accent color picker.
- Discord status under the Crakrinth name.
- A portable Windows zip and Linux builds.

## Install

Download a file from the [releases page](https://github.com/mocny-gaz/crakrinth/releases).

- Windows: `crakrinth_<version>_x64-setup.exe`.
- Windows without installing: `crakrinth_<version>_x64-portable.zip`.
- Linux, any distribution: `crakrinth_<version>_amd64.AppImage`. Make it executable with `chmod +x` and run it. It updates itself.
- Debian and Ubuntu: `crakrinth_<version>_amd64.deb`, installed with `sudo apt install ./crakrinth_<version>_amd64.deb`.
- Fedora and openSUSE: `crakrinth_<version>_x86_64.rpm`, installed with `sudo dnf install ./crakrinth_<version>_x86_64.rpm`.

The deb and rpm do not update themselves. Install the newer package to update.

The app keeps its data in `%APPDATA%\Crakrinth` on Windows and in a `Crakrinth` folder in the user data directory on Linux, which is `~/.local/share` unless `XDG_DATA_HOME` is set.

## Portable

Put an empty file named `portable` next to `Crakrinth.exe`, or use the portable zip. The settings, database, instances, logs and backups then stay in the `data` folder next to the exe. A portable copy does not update itself. Download the new zip.

## Privacy

The app sends no analytics. It contacts Modrinth for projects and versions, Microsoft and Mojang for sign in and game files, GitHub for updates, and CurseForge when you use it.

## Offline and slow connections

- Offline accounts never need the network.
- Projects and versions you have seen are kept on your computer and still show when the network fails.
- A download that breaks halfway continues where it stopped when the server allows it.
- Game assets and libraries that Modrinth App, Prism or the official launcher already have are reused after a hash check instead of being downloaded again.

## Source

Every installer on the releases page is built from this repository at its release tag by [crak-release.yml](.github/workflows/crak-release.yml).
