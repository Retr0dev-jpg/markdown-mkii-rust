# To do

## Bugs

- [ ] The size of the window is saved outside `MKII_DATA_DIR`, so the tests change the window of the installed app.
- [x] On a phone the message at the bottom lay over the button for a new note and over the last items of a menu. With
  mkii-ui it stays above them.
- [ ] On a screen at 100% the window opens with a page 1279 px wide, and `app.narrow` is `width < 1280`: the panel of the
  note becomes a drawer, and "links open notes and offer to create the missing ones" in `tests/app.test.mjs` fails. Either
  the threshold or the size of the window wants a look.
- [ ] The app takes the keyboard each time `npm run test:app` starts it, so keys typed meanwhile land in the test window
  and break the tests.
- [ ] `pick` in `tests/android.mjs` touches the first "Downloads" on the screen when the file is out of sight. With the
  drawer of the system open that is not the entry of the drawer.

## To confirm

- [ ] The window reopened smaller than it should, in the tablet layout. It was seen once, while the lid of the laptop was
  closed and the screen was shared through Parsec at another resolution, so it may not be a bug. Try again on a normal
  screen, changing the display scale between two starts. The size is restored by `window` in `app/src/system.rs`.
- [ ] On Android a letter typed right after a touch landed at the start of the text instead of at the cursor. It was seen
  only with keys sent by `adb`, in the tests, never by hand. Try with a real keyboard attached to a phone: CodeMirror
  reads the selection through `EditContext` on Android only.

## To try by hand

- [x] The app on a real phone, fingerprint included. The package was built on a PC, not the published one.
- [x] Windows Hello
- [x] Printing on Windows
- [x] Animations, printing and the import of a folder on a real phone. The package was built on a PC, not the published
  one.
- [ ] Installing a new version over the old one, on Windows and Android, with notes in the archive
- [ ] An update from inside the app, from one published version to the next: on Windows with the real key of the
  updater, on a real phone with the package of the release
- [x] The choice of the icon on a real phone
- [ ] The app with the look of mkii-ui on a real phone, on a real tablet and on Windows. So far only the tests, pictures
  and the emulator
- [ ] Windows Hello after the password was removed and chosen again

## Features

- [x] Password hint
- [x] Removing the password
- [x] Batch operations on several notes
- [x] Automatic updates, with a beta and a stable channel
- [x] On Android, a choice of app icons in the settings, so the icon can match the theme of the phone: twelve colourings of the hand-drawn sign and eight of the sign with a shadow.
- [x] Printing on Android, through the print service of the system
- [x] Import of a folder on Android

## Look

- [x] New app icon, on Windows and on Android: the hand-drawn paragraph sign, graphite on a light grey tile.
- [x] One picture of the app in the README
- [x] Animations for menus, dialogs, screens and the list, with a switch in the settings to turn them off
- [x] The look comes from mkii-ui, the library shared with the other apps

## Releases

- [x] Make the key of the updater and save it in the secrets, as `docs/development.md` says.
- [x] Check that the first build on `main` signs the installer with the key of the updater.
- [x] Choose the number of the next version: `0.2.0-beta.1`, offered only on the beta channel.
- [ ] Sign the Windows installer with SignPath Foundation: turn on two-factor authentication on GitHub, apply on
  signpath.org, then add the signing step to `build.yml` and the sentence they ask for to the README.
- [x] Check that the first build on `main` signs the APK with the release key.
- [x] The next version is the first signed with the release key, and phones refuse it over 0.1.0. Say in its notes to make
  a backup, remove the app and install it again.
- [ ] Run `npm run test:app` on GitHub too. Today it runs only on a PC.

## Not planned yet

- [ ] Sync between devices
- [ ] More than one note open at a time
