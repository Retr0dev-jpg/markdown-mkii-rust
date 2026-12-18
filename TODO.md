# To do

## Bugs

- [ ] The size of the window is saved outside `MKII_DATA_DIR`, so the tests change the window of the installed app.

## To confirm

- [ ] The window reopened smaller than it should, in the tablet layout. It was seen once, while the lid of the laptop was
  closed and the screen was shared through Parsec at another resolution, so it may not be a bug. Try again on a normal
  screen, changing the display scale between two starts. The size is restored by `window` in `app/src/system.rs`.

## To try by hand

- [x] The app on a real phone, fingerprint included. The package was built on a PC, not the published one.
- [x] Windows Hello
- [x] Printing on Windows
- [ ] Installing a new version over the old one, on Windows and Android, with notes in the archive
- [ ] An update from inside the app, from one published version to the next: on Windows with the real key of the
  updater, on a real phone with the package of the release
- [x] The choice of the icon on a real phone
- [ ] Windows Hello after the password was removed and chosen again

## Features

- [x] Password hint
- [x] Removing the password
- [x] Batch operations on several notes
- [x] Automatic updates, with a beta and a stable channel
- [x] On Android, a choice of app icons in the settings, so the icon can match the theme of the phone: twelve colourings of the hand-drawn sign and eight of the sign with a shadow.

## Look

- [x] New app icon, on Windows and on Android: the hand-drawn paragraph sign, graphite on a light grey tile.
- [x] One picture of the app in the README

## Releases

- [x] Make the key of the updater and save it in the secrets, as `docs/development.md` says.
- [ ] Check that the first build on `main` signs the installer with the key of the updater: the password in the secret
  is not verified yet. The first release after that must have a `latest.json` file.
- [ ] Choose the number of the next version: `0.2.0-beta.1` is offered only on the beta channel, `0.2.0` to everyone.
  Rename the "Unreleased" section of `CHANGELOG.md` to that number.
- [ ] Sign the Windows installer with SignPath Foundation: turn on two-factor authentication on GitHub, apply on
  signpath.org, then add the signing step to `build.yml` and the sentence they ask for to the README.
- [ ] Check that the first build on `main` signs the APK with the release key: both secrets are set, the password is not
  verified yet.
- [ ] The next version is the first signed with the release key, and phones refuse it over 0.1.0. Say in its notes to make
  a backup, remove the app and install it again.
- [ ] Run `npm run test:app` on GitHub too. Today it runs only on a PC.

## Not planned yet

- [ ] Sync between devices
- [ ] More than one note open at a time
- [ ] Printing on Android
- [ ] Import of a folder on Android
