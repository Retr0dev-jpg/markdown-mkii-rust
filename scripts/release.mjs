// What a release needs: `version` prints the one in Cargo.toml, `notes` its text from CHANGELOG.md,
// `latest <signature> <file>` writes the file the Windows app reads before it installs a new version.
import { readFileSync, writeFileSync } from 'node:fs';

const read = (name) => readFileSync(new URL(`../${name}`, import.meta.url), 'utf8').replaceAll('\r\n', '\n');

// 1.2.3 is a finished version, 1.2.3-beta.4 a trial one: the app offers it only on the beta channel.
const version = /^\[workspace\.package\][^[]*?^version = "(\d+\.\d+\.\d+(?:-beta\.\d+)?)"$/m.exec(read('Cargo.toml'))?.[1];
if (!version) throw new Error('Cargo.toml has no version like 1.2.3 or 1.2.3-beta.4');

const section = read('CHANGELOG.md')
  .split(/^## /m)
  .find((part) => part.startsWith(`${version}\n`));
const changes = section?.slice(version.length).trim();
if (!changes) throw new Error(`CHANGELOG.md says nothing about ${version}`);

const notes = `${changes}

### Files

- **Windows:** the \`.exe\` file. It is not signed, so SmartScreen shows a warning.
- **Android 8 or later:** the \`.apk\` file, for arm64 phones. It is a test build. Make a backup before installing it.
`;

/** The answer to the updater of Tauri: the installer of this version and the signature made when it was built. */
function latest(signature) {
  const releases = /^pub const RELEASES: &str = "([^"]+)";$/m.exec(read('crates/core/src/update.rs'))?.[1];
  if (!releases) throw new Error('crates/core/src/update.rs does not say where the releases are');
  const url = `${releases}download/v${version}/markdown-mkii-rust_${version}_windows-x64-setup.exe`;
  return { version, notes: changes, pub_date: new Date().toISOString(), platforms: { 'windows-x86_64': { signature, url } } };
}

const [what, from, to] = process.argv.slice(2);
if (what === 'version') console.log(version);
else if (what === 'notes') console.log(notes);
else if (what === 'latest' && from && to) writeFileSync(to, `${JSON.stringify(latest(readFileSync(from, 'utf8').trim()), null, 2)}\n`);
else throw new Error('Use: node scripts/release.mjs version | notes | latest <signature> <file>');
