// What a release needs: `version` prints the one in Cargo.toml, `notes` its text from CHANGELOG.md.
import { readFileSync } from 'node:fs';

const read = (name) => readFileSync(new URL(`../${name}`, import.meta.url), 'utf8').replaceAll('\r\n', '\n');

const version = /^\[workspace\.package\][^[]*?^version = "(\d+\.\d+\.\d+)"$/m.exec(read('Cargo.toml'))?.[1];
if (!version) throw new Error('Cargo.toml has no version like 1.2.3');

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

const what = process.argv[2];
if (what === 'version') console.log(version);
else if (what === 'notes') console.log(notes);
else throw new Error('Use: node scripts/release.mjs version|notes');
