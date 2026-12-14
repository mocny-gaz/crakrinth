# Releasing Crakrinth

A release is a tag. The workflow `.github/workflows/crak-release.yml` builds the Windows installer and the Linux AppImage, deb and rpm, signs the update files and publishes everything with one `latest.json` on GitHub Releases. The app checks that file for updates.

## One time
1. `pnpm --filter=@modrinth/app exec tauri signer generate -w crak.key`
2. Repository secrets `TAURI_PRIVATE_KEY` (contents of `crak.key`) and `TAURI_KEY_PASSWORD`.
3. Repository variable `UPDATER_PUBKEY` (contents of `crak.key.pub`).
4. Optional: secret `CURSEFORGE_API_KEY`. It is compiled into the app and readable by everyone who downloads it. Without it each person adds their own key in Settings > CurseForge.

## Every release
1. Apply the patches, then check `recode/TASKS.md` for the Windows tests that are still open.
2. Update `recode/RELEASE_NOTES.md`. The release page starts with "Based on Modrinth App <version>." and continues with this file.
3. Tag and push. A fourth number is allowed for fixes of the same base version: `crak-v0.17.10`, then `crak-v0.17.10.1`.
   ```
   git tag crak-v0.17.10
   git push origin crak-v0.17.10
   ```
   The workflow can also be started by hand with an existing tag.
4. When the run is green the release holds `crakrinth_<version>_x64-setup.exe`, the `.nsis.zip` and its `.sig`, `crakrinth_<version>_x64-portable.zip`, `crakrinth_<version>_amd64.AppImage`, its `.tar.gz` and `.sig`, the `.deb`, the `.rpm` and `latest.json`. The deb and rpm do not update themselves.
5. Install the setup file, then use Settings > Updates > Check for updates on an older build to see the update arrive.

## Publishing to Modrinth (optional)
Needs a Modrinth token with the Create versions scope in `MODRINTH_TOKEN`, the GitHub CLI (`gh`) for fetching the installer, and a finished GitHub release.

```
python recode/tools/modrinth_publish.py --tag crak-v0.17.10 --project <project slug> --dry-run
python recode/tools/modrinth_publish.py --tag crak-v0.17.10 --project <project slug>
```

Modrinth wants a game version and a loader on every version. The defaults are `1.21.1` and `fabric`, change them with `--game-versions` and `--loaders`. Modrinth's rules are written for Minecraft content, so check that a launcher is welcome on the project before uploading.

To publish from option 6 of `avd.py`, add this after the tag was pushed and the GitHub release exists:

```python
sys.path.insert(0, os.path.join(repo_dir, "recode", "tools"))
from modrinth_publish import publish_release, PublishError

try:
    publish_release(tag, project="<project slug>")
except PublishError as error:
    print(f"Modrinth: {error}")
```

Run the tests of the script with `python -m unittest` inside `recode/tools`.
