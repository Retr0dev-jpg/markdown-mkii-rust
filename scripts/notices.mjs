// Lists the packages that end in the app, with their licences.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';

const lines = [
  '# Third-party notices',
  '',
  'Markdown MkII contains these packages. Written by `npm run notices`.',
  '',
  'Figtree and JetBrains Mono are under the SIL Open Font License 1.1.',
];

function table(title, rows) {
  const unique = [...new Map(rows.map((r) => [`${r.name} ${r.version}`, r])).values()];
  unique.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
  lines.push('', `## ${title}`, '', '| Package | Version | Licence |', '| --- | --- | --- |');
  for (const { name, version, licence, url } of unique) lines.push(`| ${url ? `[${name}](${url})` : name} | ${version} | ${licence} |`);
}

// Only what is linked: no tools of the build, no tests.
const crates = new Set();
for (const target of ['x86_64-pc-windows-msvc', 'aarch64-linux-android']) {
  const tree = execFileSync('cargo', ['tree', '-p', 'mkii-app', '-e', 'normal', '--target', target, '--prefix', 'none', '-f', '{p}'], { encoding: 'utf8' });
  for (const line of tree.split('\n')) {
    const [name, version] = line.split(' ');
    if (name && version) crates.add(`${name} ${version.slice(1)}`);
  }
}
const { packages } = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1'], { encoding: 'utf8', maxBuffer: 1 << 28 }));
table(
  'Rust',
  packages
    .filter((p) => p.source && crates.has(`${p.name} ${p.version}`))
    .map((p) => ({ name: p.name, version: p.version, licence: (p.license ?? 'see the package').replaceAll('/', ' OR '), url: p.repository })),
);

const lock = JSON.parse(readFileSync('package-lock.json', 'utf8'));
table(
  'JavaScript',
  Object.entries(lock.packages)
    .filter(([path, p]) => path && !p.dev && !p.optional)
    .map(([path, p]) => ({ name: path.split('node_modules/').at(-1), version: p.version, licence: p.license ?? 'see the package', url: '' })),
);

writeFileSync('THIRD-PARTY-NOTICES.md', `${lines.join('\n')}\n`);
