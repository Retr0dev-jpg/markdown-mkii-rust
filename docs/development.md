# Development

## Tools

- Rust 1.95 or later and Node 22 or later.
- Windows: the C++ build tools of Visual Studio. WebView2 is part of Windows 11.
- Android: the SDK, an NDK, a JDK 17 or later and the Rust targets:

```powershell
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
$env:ANDROID_HOME = 'C:\Android\SDK'
$env:NDK_HOME = 'C:\Android\SDK\ndk\<version>'
```

## Run

```powershell
npm install
npm run tauri dev
npm run tauri android dev
```

Set `MKII_DATA_DIR` to an empty folder to keep trial data away from your notes. With it set, the app may run beside the
installed one and never looks for the archive of the first program.

## The library of the interface

The look comes from [mkii-ui](https://github.com/Retr0dev-jpg/mkii-ui), which `package.json` names by tag. To change it
together with the app, clone it beside this folder, point at it with `"mkii-ui": "file:../mkii-ui"` and run
`npm install` here and in the library: Vite already reads that folder. Put a tag back before pushing, because the build
on GitHub cannot see a local folder, then run `npm install` and `npm run notices`.

## Build

```powershell
npm run tauri build
npm run tauri android build -- --apk --target aarch64
```

The Windows installer is in `target/release/bundle/nsis`, the Android packages in
`app/gen/android/app/build/outputs/apk`.

Keep `productName` different from "Markdown MkII": the installer makes a folder with that name in `%LOCALAPPDATA%`, and
that one belongs to the first program, with its notes in it.

If Gradle stops with "Unable to establish loopback connection", give Java another folder for its sockets:
`$env:JAVA_TOOL_OPTIONS = '-Djdk.net.unixdomain.tmpdir=C:\path\without\spaces'`.

The release package for Android must be signed with your own key: follow
[the guide of Tauri](https://v2.tauri.app/distribute/sign/android/). Keep the key out of the repository and make a copy of
it: without it nobody can update an installed app. The Windows installer is not signed, so SmartScreen warns about it.

## Tests

| Command | What it checks |
| --- | --- |
| `cargo test -p mkii-core` | Archive, ciphers, Markdown, import, export, old archive. Also writes `ui/src/lib/gen`. |
| `npm test` | Saving queue, dates, editing commands, shortcuts. |
| `npm run check` | Types and accessibility of the interface. |
| `npm run test:app` | The real Windows app, driven through the debugging port of WebView2, file dialogs included. |
| `npm run test:android` | The real Android app on an emulator or phone connected with adb: keyboard, back button, files, folders, printing, sharing, protection. |

`npm run test:app` uses the app in `target`, release first. Build one with `npm run tauri build -- --no-bundle`, adding
`--debug` for a quicker build, or give its path in `MKII_APP`. `MKII_SHOTS` is a folder for pictures of the failures.
Each start of the app takes the keyboard: leave it alone until the tests end, or what you type lands in them.

The tests of the updates run only on a debug build: it reads the releases from the address in `MKII_UPDATE_URL`, where
the tests put a small server in the place of GitHub. One of them offers an installer with a made-up signature, which the
app must refuse. A debug build and an app with `MKII_DATA_DIR` never look for a new version by themselves.

`npm run test:android` **deletes the data of the app on that device**. It needs a debug package, already installed, a
phone-sized screen and the keyboard of Google:

```powershell
npm run tauri android build -- --debug --apk --target x86_64
adb install -r app/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
npm run test:android
```

The debug package is well over a gigabyte: if the device has no room for the new one beside the old, remove the app
first with `adb uninstall io.github.retr0devjpg.mkii`. An emulator started with `-no-window` needs `-gpu host` too, or it
draws in software and the system ends the app for lack of memory.

Windows Hello, the biometrics of a phone and printing need a person: try them by hand before a release. An emulator can
play the finger with `adb emu finger touch 1`.

## The Android project

`app/gen/android` was created by Tauri and then changed, so do not create it again. Ours are `MainActivity.kt` (system bars,
keyboard, protected screen, the icon in the launcher, printing, the start of an update), `FolderPlugin.kt` (the folder to
import), the version in `build.gradle.kts`, the manifest (no cloud backup, one `<activity-alias>` for each icon), the icons,
the colours and `data_rules.xml`.

## Icons

`ui/src/lib/appicons.json` has the two signs and the twenty colourings. `npm run icons` writes everything else from it:
`app/icons` for Windows, and for Android the drawables, the colours and the `<activity-alias>` entries of the manifest.
Do not run `tauri icon` by hand: it would leave its own Android icons beside ours. The first entry of the list is the
icon of a new installation; on Android the settings offer the others.

## Releases

`.github/workflows/build.yml` checks and builds every push to `main` and every pull request. When the version in
`Cargo.toml` has no release yet, a push to `main` also publishes one, with the installer, the Android test package and the
text of that version from `CHANGELOG.md`. To make a release:

1. Change `version` in `Cargo.toml`. The app, the installer and the Android package read it from there.
2. Add a section with the same number at the top of `CHANGELOG.md`. Without it the build stops.
3. Run `cargo check`, which writes the version in `Cargo.lock`, and push to `main`.

A version like `1.2.3-beta.4` is published as a pre-release: only the apps on the beta channel are offered it. `1.2.3` is
for everyone. On Android a beta counts less than its finished version, and at most 98 betas fit before it.

The Android package is signed with the key in the `ANDROID_KEYSTORE` secret, in base64. It must never change: a phone
refuses an update signed with another key. Its password is in the `ANDROID_KEYSTORE_PASSWORD` secret. Only 0.1.0 was
signed with a debug key.

### The key of the updater

The Windows app installs a new version only if its installer is signed with the key whose public half is in
`app/tauri.conf.json`, under `plugins.updater.pubkey`. Without one the app only opens the page of the release. A fork
needs its own pair:

1. `npm run tauri signer generate -- -w <a file outside the repository>`, with a password.
2. Put the public key it prints in `plugins.updater.pubkey`.
3. Save the content of the private file in the `TAURI_SIGNING_PRIVATE_KEY` secret and its password in
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

With the secret the build signs the installer and the release gets `latest.json`, which the app reads. Keep a copy of the
private key: installed apps refuse an installer signed with another one. Android needs none of this: the system checks
the key of the package.

## Third parties

`npm run notices` writes `THIRD-PARTY-NOTICES.md` with every package that ends in the app and its licence. Run it after
changing the dependencies. A new licence must be compatible with the GPL 3.0.
