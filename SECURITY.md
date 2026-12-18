# Security

## Reporting a vulnerability

Do not open a public issue. On GitHub, open the **Security** tab of this repository and choose **Report a vulnerability**:
only the maintainer can read it.

Write:

- the app version and the Windows or Android version
- what an attacker gets, and what they need first (a copy of the archive, the unlocked device, a file you import)
- the steps, tried on a test archive

Do not send real notes, passwords or recovery codes.

Fixes go in the latest version only. The app says when there is one, unless that check is turned off, and installs it
when asked.

## What to report

- Reading a protected note, its versions or its attachments without the password, the recovery code or the device unlock
- Protected text, passwords or keys written to disk or to a log in the clear
- A note or an imported file that runs code, or reads files it should not
- A picture downloaded from the web while **Load remote pictures** is off
- An update installed from the app that is not a release of this repository

## Known limits

These are known and do not need a report:

- Notes that are not protected are stored in the clear.
- The title, category and tags of a protected note are visible unless **Hide all the details** is on. Its dates, colour and state
  always are.
- A program running with your rights can read the notes while they are unlocked.
- Someone who can write to the archive can delete a protected note or put back an older copy of it, and the app does not
  notice.
- Changing the password does not change old backups: they still open with the old one.
- Exported files and copied text are in the clear.

How the encryption works: [docs/protected-notes.md](docs/protected-notes.md).

The encryption has not been reviewed by an outside expert.
