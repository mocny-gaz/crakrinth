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

## Source

Every installer on the [releases page](https://github.com/mocny-gaz/crakrinth/releases) is built from this repository at its release tag by [crak-release.yml](.github/workflows/crak-release.yml).
