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
| `npm run test:android` | The real Android app on an emulator or phone connected with adb: keyboard, back button, files, sharing, protection. |

`npm run test:app` uses the app in `target`, release first. Build one with `npm run tauri build -- --no-bundle`, adding
`--debug` for a quicker build, or give its path in `MKII_APP`. `MKII_SHOTS` is a folder for pictures of the failures.

`npm run test:android` **deletes the data of the app on that device**. It needs a debug package, already installed, a
phone-sized screen and the keyboard of Google:

```powershell
npm run tauri android build -- --debug --apk --target x86_64
adb install -r app/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
npm run test:android
```

Windows Hello, the biometrics of a phone and printing need a person: try them by hand before a release. An emulator can
play the finger with `adb emu finger touch 1`.

## The Android project

`app/gen/android` was created by Tauri and then changed, so do not create it again. Ours are `MainActivity.kt` (system bars,
keyboard, protected screen), the version in `build.gradle.kts`, the manifest (no cloud backup), the icon, the colours and
`data_rules.xml`.

`npx tauri icon` would write its own Android icons over ours: after changing `app/icons/app.svg`, update
`drawable/icon_front.xml` by hand.

## Releases

`.github/workflows/build.yml` checks and builds every push to `main` and every pull request. When the version in
`Cargo.toml` has no release yet, a push to `main` also publishes one, with the installer, the Android test package and the
text of that version from `CHANGELOG.md`. To make a release:

1. Change `version` in `Cargo.toml`. The app, the installer and the Android package read it from there.
2. Add a section with the same number at the top of `CHANGELOG.md`. Without it the build stops.
3. Run `cargo check`, which writes the version in `Cargo.lock`, and push to `main`.

The Android package is signed with the key in the `ANDROID_KEYSTORE` secret, in base64. It must never change: a phone
refuses an update signed with another key. For now it is a debug key, whose password is `android`; for a key with another
password add the `ANDROID_KEYSTORE_PASSWORD` secret.

## Third parties

`npm run notices` writes `THIRD-PARTY-NOTICES.md` with every package that ends in the app and its licence. Run it after
changing the dependencies. A new licence must be compatible with the GPL 3.0.
