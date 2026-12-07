# Tasks

Edit freely. Mark done with [x].

## Series on v0.17.10
- [x] P0 Handoff and task list
- [x] P1 Offline accounts (backend, command, UI). app-lib check and frontend typecheck pass; needs an on-device test on Windows
- [x] P2 Auto update is one toggle, default off, no checks while off (vue-tsc and prettier pass)
- [x] P3 Updater endpoint and Windows release workflow for the fork (workflow untested until you push a tag)
- [x] P4 Version picker plus confirm button, "Check for updates" button (compiles; needs a real release on the fork to test end to end)
- [x] P5 Backup before downgrade, schema downgrade, restore on upgrade (unit test passes; needs a real downgrade on your machine)
- [x] P6 Import from an existing Modrinth folder (instances, app.db data, settings, accounts) (unit test passes; needs a real folder on your machine)
- [x] P7 Offline accounts: safe log redaction token, skin and cape changes blocked with a clear message (re-add offline accounts made with patch 0002)

## Fixes found by logs
- [x] avd.py: CI=1 broke `keys`, missing corepack on Node 25 and newer broke `build`
- [x] Offline username uses a native input, upstream removed StyledInput in the 0.20 line
- [x] Port script now runs the real frontend build; all earlier tag zips were removed and are being rebuilt

## Identity
- [x] Rebrand to Crakrinth: identifier, product name, data folder, backups folder, deep link scheme, no file association (installs next to Modrinth App)
- [x] No launcher-files.modrinth.com calls
- [ ] Windows: install next to stock Modrinth App and run both; use Settings, Import on %APPDATA%\\ModrinthApp

## Removal
- [x] Brand logo files swapped for the Crakrinth logo, unused Modrinth brand assets deleted
- [x] Ads, cookie consent, Modrinth+ upsell, analytics and survey removed
- [x] Decide the left assets: cube.png, thinking.webp, excited.webp, ModrinthIcon uses and tell user their path (all four took option A; deleted paths: apps/app-frontend/src/assets/loading/cube.png, packages/assets/branding/rinthbot/thinking.webp, packages/assets/branding/rinthbot/excited.webp; ModrinthIcon stays exported from packages/assets/index.ts for the website but the app and packages/ui no longer use it)
- [x] Modrinth Hosting removed from the app: Servers and hosting pages, routes, sidebar button, update modal, Intercom bubble, server invites
- [x] Delete the unreachable server install code behind ?sid= in Browse.vue, project/Index.vue and providers/setup/server-install-content.ts (0034, also the sid check in App.vue; eslint no-undef, vue-tsc, prettier and the frontend build pass; needs a click test on Windows: Browse, project page, Install, Play)

## Icons
- [x] App icons from 6_2 (full), in-app logo from 6 (transparent)
- [x] License text: README modified fork notice with date and license, packages/assets/COPYING.md no longer excludes Crakrinth's own artwork
- [ ] Windows: check the desktop icon, taskbar, installer and splash screen

## Review fixes
- [x] Cookie popup, news bar and hosting button gone (ads, news and hosting patches)
- [x] All Modrinth artwork gone: Rinthbot, illustrations folder, mascot text, Discord Rich Presence no longer sends the Modrinth logo; the logo export is CrakrinthIcon
- [x] Modrinth sign in is opt in under Settings, Modrinth account, with a warning; Profile and Social tabs, the sign in button and the friends list are hidden until it is on
- [x] Privacy tab removed; Discord Rich Presence is in Behavior
- [x] Offline username field is full width
- [x] Optimised Java switch in Java installations (greyed out without Modrinth App; checks the default folder and imported folders)
- [x] Import asks what to import: everything by default, Choose what to import opens the export modpack picker
- [x] Settings corner and every visible Modrinth App string say Crakrinth; what is left names Modrinth the service (account, API, modpack format, package scope)
- [x] Discord shows the name of the Discord application behind the client id: now uses the Crakrinth application id 1577681438252212395
- [ ] Version picker needs a second release before it lists anything else

## Review v2
- [x] Creating an instance failed with release_ads_window_hold is not defined and needed two clicks: the ad window calls left in App.vue are gone (patch 0017)
- [x] Home screen says Crakrinth is a fork of Modrinth App; About tab in Settings; small green About link above the settings icon
- [x] Artwork above No instances found removed
- [x] Brand gradients are graphite and steel grey like the logo
- [x] Import shows in the modpack progress popup
- [ ] Imported instances do not show in the library: needs the import result line (how many instances and accounts) and the version of the stock Modrinth App

## Fork identity
- [x] Support links in the error dialogs point to the fork issues page (0024)
- [x] Settings shows Based on Modrinth App <version>; installer description says fork (0025)
- [x] First start corner popup says it is a fork, stays 20 seconds, has an About button (0026)
- [x] Content from Modrinth label on Browse and project pages (0027)
- [x] Grey accent (0028), replaced by the accent color picker below
- [x] Release notes start with Based on Modrinth App <version> and continue with recode/RELEASE_NOTES.md (0029)
- [x] User agent stays as it is, decided
- [x] Discord Rich Presence name: application id 1577681438252212395 is set in state/discord.rs. Check on Discord that the application is named Crakrinth and has the app icon uploaded

## Review v3 (crakv3_review.txt)
- [x] Gray looked dead: Settings, Appearance has an accent color picker with a reset button, default cyan #22d3ee, text color flips to black or white by brightness, gradients follow the accent (pending patch 0031)
- [x] Import failed with Cannot add a custom skin for an unknown Minecraft user UUID (SQLite code 1811): minecraft_users is copied before the skin tables, instance folders are copied only after the database inserts and are deleted again if anything fails. This was also why imported instance folders existed without instances in the library (pending patch 0030)
- [ ] Windows test: import a stock Modrinth data folder that has custom skins, restart, instances and skins are there
- [ ] Windows test: pick an accent color, restart, it stays; reset gives cyan
- [ ] Run cargo test -p theseus db_import on Windows (new regression test with a custom skin, not run in the sandbox)

## CurseForge mods and Discord (2026-12-03)
- [x] CurseForge as a second source of mods: Modrinth/CurseForge switch (Modrinth default) at the top of the Discover sidebar on the mods tab, also when adding mods to an instance; search text, version, loader and sort carry over
- [x] CurseForge results use the same cards with a CurseForge badge; mod page in the app (description, files, gallery); install into an instance with required dependencies, replace a file, update one or all
- [x] Content tab shows a source badge, CurseForge links and updates; mods of both sources can sit in one instance
- [x] API key: Settings > CurseForge, or compiled in through the optional CURSEFORGE_API_KEY secret of the release workflow. Needs a key from console.curseforge.com, none ships with the app
- [x] Friend maker (Settings > Behavior, on by default): the Discord status shows the singleplayer world or the multiplayer server; local network servers are never shown
- [x] Offline and slow connections: Home no longer waits on or fails from the featured lists, library cards use cached data, and cache lookups that tolerate missing data stop waiting after 5 seconds
- [ ] Test CurseForge with a real key on Windows: search, filters, install, deps, update, switch file, blocked mod, wrong key, no network
- [ ] CurseForge limits: one version, one loader and one category per search; hide installed filters the loaded page only; mods only (no resource packs, shaders, modpacks); no installs into a new instance from the picker
- [ ] Friend maker: leaving a server to the menu keeps showing the server until the next change, Minecraft does not log it

## New requests (2026-12-04)
- [x] Export the Crakrinth app settings for sharing (Settings > Share settings, written and tested, needs a click test on Windows): one file that can be imported on another computer. Include theme and accent color, behavior toggles (Discord, friend maker), default instance settings, Java arguments and memory, feature flags. Leave out accounts, tokens, the CurseForge API key and local paths. Show what is in the file before it is imported
- [ ] Debloat, fewer processes: count what runs (the app, the WebView2 processes, helper threads and timers), then cut what is not needed: background polling and sockets that run without a reason, unused plugins and features, duplicate watchers. Measure before and after in Task Manager
- [ ] Optimise, faster clicks and load speeds: find the slow pages and clicks first (profile startup, route changes, the content tab, Browse), then remove blocking awaits, lazy load routes and modals, defer heavy queries, check list rendering and the SQLite queries. Measure before and after
- [ ] Decide: how updates should work (see the explanation in chat). Current way is the signed Tauri updater with a full installer. Option: update only the web part (like Vencord updates its bundle) and keep full installers for Rust changes

## Release preparation (2026-12-04)
- [x] recode/RELEASE_NOTES.md lists everything since the Modrinth App; recode/RELEASING.md has the steps for a release
- [x] recode/tools/modrinth_publish.py uploads a GitHub release to Modrinth (12 tests, dry run included)
- [ ] avd.py option 6: the file was not in the repository or the sandbox, so it could not be edited. The hook that makes option 6 publish to Modrinth is in recode/RELEASING.md. Send avd.py to have it edited directly
- [ ] Decide the Modrinth project slug, loaders and game versions for the upload, and whether a launcher is allowed on Modrinth

## Crystal Launcher import
- [x] Instance importer for Crystal Launcher is written and wired in (packages/app-lib/src/api/pack/import/crystal.rs, launcher type Crystal in the import dialog): finds %APPDATA%\Crystal-Launcher, lists instances\*\.minecraft, reads the Minecraft version and loader from versions\<id>\<id>.json, copies mods, config, saves, resource packs, shader packs and options, skips caches, libraries and logs, then installs the game. 11 tests pass. Not tested on a real Crystal Launcher install, so the folder name and layout are still an assumption
- [ ] Import all data from Crystal Launcher (instances, accounts, settings, Java paths, whatever it stores), bug proof and smooth, no errors. Instances are done (below), accounts, settings and Java paths are not because no source describes their files
- [ ] Received CrystalLauncherN.zip on 2026-11-30: it is only the bootstrap installer (Install_Crystal_Launcher.exe, .NET, bootstrap rev. 60, plus a per user crystal.clkey and a README). It holds no instance or settings layout. Strings show a Java wrapper (package ovh.leszczu8023.crystalwrapper), official sites crystal-launcher.pl and crystal-launcher.net, data under AppData (ProgramData when the path has non ASCII characters). Still needed: the installed launcher folder
- [ ] Web findings (2026-12-03, not yet checked on a real install): a sandbox run of CrystalLauncherN.exe with wrapper v34 shows the install root %APPDATA%\Crystal-Launcher with launcher.jar and runtime\64\<jdk>\bin\javaw.exe, started as `-Dcrystal.wrapper.version=34 -Dcrystal.runtimedir=<jdk> -cp launcher.jar ovh.leszczu8023.crystalwrapper.Main`. Game logs of older versions show instances at %APPDATA%\Crystal-Launcher\instances\<instance id>\.minecraft (mods, config, saves, libraries, crash-reports), shared assets in %APPDATA%\Crystal-Launcher\assets, instance ids like u.bmc or Crystal_Lands, and a version id like 1.18.2-forge-40.1.52. No source describes the file that lists instances, accounts or settings
- [ ] Plan once the folder is confirmed: scan instances\*\.minecraft, take the Minecraft version and loader from .minecraft\versions\<id>\<id>.json, copy mods, config, saves, resourcepacks, shaderpacks and options.txt; ask the user before touching accounts. To confirm, the user runs in PowerShell: Get-ChildItem "$env:APPDATA\Crystal-Launcher" -Depth 3 | Select-Object -ExpandProperty FullName > crystal-tree.txt and sends crystal-tree.txt
- [ ] Needed from the user first: what Crystal Launcher is (name of the maker or a link), its data folder path on Windows, a file tree listing or a zip of one instance and its settings and accounts files (tokens removed), and which data to bring over
- [ ] Only start after the Windows tests above pass. Reuse the Modrinth App import: the instance picker (FileTreeSelect), the PackImport progress popup, the remembered folder, copy folders after the database work and remove them again on failure

## License review
- [x] UI logo components (brand/AnimatedLogo.vue, brand/TextLogo.vue, servers/ModrinthServersIcon.vue) and their exports removed
- [x] DMG background image and its config removed
- [x] README links packages/ui/COPYING.md; root COPYING.md no longer lists deleted cover images; packages/blog/COPYING.md updated
- [x] Blog articles and images deleted (user ran git rm, commit 375110e81)
- [x] (done by the website removal, nothing left to delete) Optional: delete restricted website branding: git rm -r apps/frontend/src/components/brand apps/frontend/src/public/favicon.ico apps/frontend/src/public/favicon-light.ico apps/frontend/src/assets/images/404.svg (breaks only the website build, the app typechecks without them, tested)
- [ ] Remake the icons as Crakrinth artwork (paths below)
- [x] Rinthbot images removed, illustrations removed, index.ts has no Modrinth or Rinthbot exports
- [x] README and apps/app/Cargo.toml say Crakrinth
- [ ] Icons and logo: nothing changed yet, as decided
- [x] Section 6: check every place the installers are published links to this repository (only apps/app/README.md pointed to modrinth.com/app and a deleted cover image, now the fork releases page, 0035; packages/ui OpenInAppModal links modrinth.com/app but only the website uses it)
- [x] Blog and news screenshots in packages/blog and apps/frontend/src/public/news are Modrinth's and are still in the repo (checked on the fork HEAD: both are gone, packages/blog holds only code and docs)
- [x] .github/workflows/theseus-build.yml kept the old Modrinth App workflow name, dev product identifiers and artifact patterns: deleted it and theseus-release.yml, which was triggered by it and uploaded to launcher-files.modrinth.com; Cargo.toml comments and HANDOFF.md updated (0032)
- [x] packages/ui/COPYING.md referred to src/components/servers/MedalBackgroundImage.vue: the file was not deleted, it moved to src/components/servers/marketing/, so the entry now has the real path (0033)
- [ ] Decide: Medal files in packages/ui/src/components/servers/marketing (MedalBackgroundImage.vue, MedalServerListing.vue, MedalServerCountdown.vue, their story and index.ts export) load Medal artwork from cdn-raw.modrinth.com. The website is gone and the app never used them. Only the hosting layouts in packages/ui (layouts/wrapped/hosting and others) still use them, and nothing renders those either. Option: git rm the hosting layouts and the Medal files together with the COPYING.md entry (needs a typecheck of the app and ui after)

## Website removal (2026-11-30, only the app is left)
- [x] git rm -r: apps/frontend, apps/docs, apps/labrinth, apps/daedalus_client, apps/app-playground, packages/moderation, labrinth-derive, modrinth-log, modrinth-maxmind, modrinth-util, neverbounce, xredis, muralpay, sqlx-tracing (run as commands, they are too big for a patch)
- [x] Cargo.toml: members and 72 unused workspace dependencies removed, release-labrinth profile removed; Cargo.lock only lost entries (1225 to 874 packages, none added or changed)
- [x] pnpm-lock.yaml regenerated (workspace is 11 projects), @sentry/cli removed from onlyBuiltDependencies, root scripts web:dev, web:build, docs:dev, pages:build, prepr:frontend:web removed
- [x] Workflows deleted: frontend-deploy, frontend-preview, labrinth-build, daedalus-docker, daedalus-run, cmd-deploy, slash-cmds; turbo-ci lost the labrinth and sqlx steps; crak-release.yml untouched
- [x] docker-compose.yml, .dockerignore, labrinth scripts, web/hosting/API issue templates removed; crowdin, typos, gitignore, idea, vscode, mergify and AGENTS.md cleaned
- [x] packages/blog keeps only changelog.ts (packages/ui imports its types); the article compile and check scripts were website only
- [ ] standards/frontend/CROSS_PLATFORM_PAGES.md and FETCHING_DATA.md still describe the Nuxt website in their examples; rewrite or delete them
- [ ] Decide: remove the unused hosting layouts and Medal files from packages/ui (see License review)

## Tools
- [x] avd.py helper for Windows (branches, patches, build, keys, release)

## Needs user input
- [ ] Decide: App.vue still fetches https://api.modrinth.com/appCriticalAnnouncement.json?version=<app version> on start. Keep it or remove it
- [x] Fork repo: mocny-gaz/crakrinth
- [ ] Generate the updater keypair; set secrets TAURI_PRIVATE_KEY and TAURI_KEY_PASSWORD and variable UPDATER_PUBKEY (steps at the top of .github/workflows/crak-release.yml)
- [x] Release workflow for Windows builds on the fork (written, untested)

## Windows test checklist (you)
- [ ] Add an offline account, launch a world offline
- [ ] Toggle Automatic updates on and off; confirm no update traffic while off
- [ ] Tag crak-v0.17.10 builds a release; Check for updates lists it
- [ ] Downgrade and upgrade between two releases; backups appear in %LOCALAPPDATA%\\Crakrinth\\Backups\\app-db
- [ ] Import a stock Modrinth data folder, restart, instances and accounts are there
- [ ] Import: Choose what to import, pick two instances, only those arrive
- [ ] Java installations: switch is on and uses the Modrinth App Java when it is installed, greyed out when it is not
- [ ] Sign in is hidden until Settings, Modrinth account is on

## Forward port (rebase the series onto each tag, fix conflicts, one patch set per tag)
- [ ] v0.18.0 v0.18.1 v0.18.2
- [ ] v0.19.0 v0.19.1 v0.19.2
- [ ] v0.20.0 v0.20.1 v0.20.2 v0.20.3 v0.20.4 v0.20.5
- [ ] v0.21.0 to v0.21.11
- [ ] v0.22.0 v0.22.1
- [ ] v0.23.0 v0.23.1 v0.23.2 v0.23.3

## To do (decided by the user, not yet done)
- [x] Remove the Pride campaign and Plus badge helpers (7 files, about 71 mentions). Remove only, do not implement the replacement. (banner, helpers/user-campaigns.ts, pride_fundraiser flag, api-client campaign module, Skins page gating, bundled Pride skins; frontend build and prettier pass)
- [x] Remove the news widget (1 file, about 15 mentions). Remove only. (App.vue sidebar list and the modrinth.com/news feed request; frontend build and prettier pass)

## rules
1 ALWAYS CHECK DOES THE PATCH APPLY CHECK THE FULL ORDER OF PATCHES(the ones sending now) DO THEY APPLY PROPERLY OR NOT
2 genuinely follow rules 1
3 Smallest diff wins. Three similar lines beat premature helper. (But when updating keep everything consistent with each other)
4 Less code with same behavior always wins. Equivalent solutions: shorter one ships. Compression is intelligence, but not an excuse on lazyness or forgetting.
5 Don't over-guard. Check only conditions that can actually occur. Dead defensive code isn't safety.
6 No comments unless asked. Keep existing ones, they carry context.
7 Delete dead code. Don't comment out.
8 Natural human text in errors, descriptions, toasts. No dashes, no robotic phrasing. Descriptions start capitalized, end with period.
9 One patch per concern. But when updating keep everything consistent with each other.
10 Be efficient with resource usage. Don't waste limit/tokens
11 genuinely follow rule 1 (and 10 where possible)
12 ALWAYS pull the repo first unless the user says nothing was added yet. When unsure, pull it
13 Send only the new patches, never resend old ones. Patches are normal .patch files
14 Check the loose names too: run eslint with no-undef on App.vue and the other plain JS components after removing code, vue-tsc does not check them

## Icons to remake
- apps/app/icons/128x128.png (128), 128x128@2x.png (256), icon.png (512)
- apps/app/icons/icon.ico, icon.icns, favicon.ico
- apps/app/icons/Square30x30Logo.png, Square44x44Logo.png, Square71x71Logo.png, Square89x89Logo.png, Square107x107Logo.png, Square142x142Logo.png, Square150x150Logo.png, Square284x284Logo.png, Square310x310Logo.png, StoreLogo.png (50)
- apps/app/icons/apple.icon/Assets/Crakrinth logo.svg
- .idea/icon.svg
- packages/assets/branding/logo.svg
- apps/app-frontend/src/assets/crakrinth.png (256, splash and settings)

## Linux (2026-12-04)
- [x] crak-release.yml builds Windows and Linux (AppImage, deb, rpm) and publishes both in one latest.json. Not run on GitHub yet, only the YAML and the file names were checked
- [x] Fixed in the Windows build: Tauri 2 has no "updater" bundle, so `--bundles nsis,updater` would have failed (checked with the Tauri CLI 2.5.0 help). It is `--bundles nsis` now, the update files come from createUpdaterArtifacts
- [x] The AppImage updates itself. A deb or rpm install says clearly that it cannot, instead of failing in the middle of an update
- [x] README has install steps and Linux notes, release notes and releasing steps mention Linux
- [ ] Test on a real Linux machine: start the AppImage, update from an older AppImage, install the deb and the rpm, Discord status, Java detection, import from Modrinth App (~/.local/share/ModrinthApp), the blank window workaround
- [ ] macOS is not built or tested
