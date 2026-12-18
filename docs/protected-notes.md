# Protected notes

## Keys

- A random 256-bit **master key** encrypts the protected notes, their versions and their attachments with
  XChaCha20-Poly1305. Each record has its own nonce and is bound to its place, so records cannot be exchanged.
- The archive has the master key only wrapped: by the **password** (Argon2id, 64 MiB, 3 passes), by the **recovery code**
  (160 random bits, HKDF-SHA-256) and, if the user wants, by a key that the **device** keeps behind Windows Hello or the
  Android Keystore.
- Changing the password wraps the same key again. A new recovery code makes the old one useless.
- The size of a record is rounded up, so it does not tell the exact length of a note.

A password has at least 10 characters. Without the password, the code and the device nobody can open the notes, the
author of the program included.

The user may add a **hint** of up to 120 characters. It is stored in the clear, because it is read while the notes are
locked, so the app refuses one that contains the password or a piece of it. A new password takes the old hint away.

**Remove the password** asks for it, then decrypts every protected note, version and attachment in one transaction and
deletes the wrapped keys, the one of the device included. What was protected becomes a normal note. A backup made before
still needs the old password.

## What stays visible

While the notes are locked, the archive shows that a note exists, its dates, colour and state, its title, category and
tags. With **Hide all the details** the title, the category and the tags are encrypted too. Text, versions and attachments are
always encrypted, and never enter the search index.

Protecting a note removes its old text, versions and attachments from the file: freed pages are overwritten
(`secure_delete`) and the journal is emptied.

## Locking

The notes lock after the chosen minutes without activity, when the user asks, when the app closes and when the device
wakes up after a longer time. Text not saved yet waits in memory and is saved after the next unlock.

## Limits

- While the notes are unlocked their text is in the memory of the app and of the web view. Keys and passwords are
  wiped in Rust; JavaScript gives no way to wipe a string.
- A program with the rights of the user can read the memory or the screen. This protects an archive that is copied or
  stolen, not a device that is already compromised.
- Exports and copied text are in the clear.
- A backup keeps the notes encrypted and does not include the key of the device: after a restore the password is needed.
- On Android the system does not capture the screen while a protected note is open.
