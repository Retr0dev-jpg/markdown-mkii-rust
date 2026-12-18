// Writes the icon of the app and its Android variants from ui/src/lib/appicons.json. Run it with `npm run icons`.
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const { signs, stroke: STROKE, lift: LIFT, drop: DROP, edge, icons } = JSON.parse(readFileSync(join(root, 'ui/src/lib/appicons.json'), 'utf8'));
const android = join(root, 'app/gen/android/app/src/main');
const res = join(android, 'res');
const write = (path, text) => writeFileSync(path, text.replaceAll('\r\n', '\n'));

const [first] = icons;
write(
  join(root, 'app/icons/app.svg'),
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96" width="1024" height="1024">
  <rect x=".75" y=".75" width="94.5" height="94.5" rx="22" fill="${first.back}" stroke="${edge}" stroke-width="1.5"/>
  <path d="${signs.hand}" fill="none" stroke="${first.sign}" stroke-width="${STROKE}" stroke-linecap="round" stroke-linejoin="round"/>
</svg>
`,
);

// The pictures for Windows. The command also fills the Android project with pictures that the vectors below replace.
execFileSync(process.execPath, [join(root, 'node_modules/@tauri-apps/cli/tauri.js'), 'icon', 'app/icons/app.svg', '-o', 'app/icons'], { cwd: root, stdio: 'inherit' });
for (const made of ['mipmap-anydpi-v26', 'mipmap-mdpi', 'mipmap-hdpi', 'mipmap-xhdpi', 'mipmap-xxhdpi', 'mipmap-xxxhdpi', 'values/ic_launcher_background.xml']) {
  rmSync(join(res, made), { recursive: true, force: true });
}

// Android shows the middle 72 of 108 units, in a shape of its own: the drawing takes 92% of that square.
const round = (n) => Math.round(n * 1000) / 1000;
const SCALE = round((72 / 96) * 0.92);
const MOVE = round(18 + (72 - 96 * SCALE) / 2);
const group = (move, inside) => `<group android:translateX="${move}" android:translateY="${move}">${inside}</group>`;
const hand = (colour) =>
  `<path android:pathData="${signs.hand}" android:strokeColor="${colour}" android:strokeWidth="${STROKE}" android:strokeLineCap="round" android:strokeLineJoin="round" />`;
const solid = (colour, alpha = 1) => `<path android:pathData="${signs.shadow}" android:fillColor="${colour}"${alpha < 1 ? ` android:fillAlpha="${alpha}"` : ''} />`;
const vector = (inside) => `<?xml version="1.0" encoding="utf-8"?>
<!-- Written by scripts/icons.mjs. -->
<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="108dp" android:height="108dp" android:viewportWidth="108" android:viewportHeight="108">
    <group android:scaleX="${SCALE}" android:scaleY="${SCALE}" android:translateX="${MOVE}" android:translateY="${MOVE}">
        ${inside}
    </group>
</vector>
`;
const drawing = (icon) => (icon.shadow ? group(LIFT, group(DROP - LIFT, solid(icon.shadow)) + solid(icon.sign)) : hand(icon.sign));

for (const dir of ['drawable', 'mipmap-anydpi']) {
  for (const file of readdirSync(join(res, dir))) if (/^ic_/.test(file)) rmSync(join(res, dir, file));
}
// One colour, which the phone replaces with its own when the icons follow the wallpaper.
write(join(res, 'drawable/ic_mono_hand.xml'), vector(hand('#000000')));
write(join(res, 'drawable/ic_mono_shadow.xml'), vector(group(LIFT, group(DROP - LIFT, solid('#000000', 0.4)) + solid('#000000'))));
for (const icon of icons) {
  write(join(res, `drawable/ic_${icon.id}.xml`), vector(drawing(icon)));
  write(
    join(res, `mipmap-anydpi/ic_${icon.id}.xml`),
    `<?xml version="1.0" encoding="utf-8"?>
<!-- Written by scripts/icons.mjs. -->
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_${icon.id}" />
    <foreground android:drawable="@drawable/ic_${icon.id}" />
    <monochrome android:drawable="@drawable/ic_mono_${icon.shadow ? 'shadow' : 'hand'}" />
</adaptive-icon>
`,
  );
}
write(
  join(res, 'values/icons.xml'),
  `<?xml version="1.0" encoding="utf-8"?>
<!-- Written by scripts/icons.mjs. -->
<resources>
${icons.map((i) => `    <color name="ic_${i.id}">${i.back.toUpperCase()}</color>`).join('\n')}
</resources>
`,
);

// The launcher shows the one alias that is on. The first is the icon of a new installation.
const aliases = icons
  .map(
    (icon, i) => `        <activity-alias
            android:name=".Icon${icon.id.toUpperCase()}"
            android:targetActivity=".MainActivity"
            android:icon="@mipmap/ic_${icon.id}"
            android:enabled="${i === 0}"
            android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity-alias>`,
  )
  .join('\n');
const manifest = join(android, 'AndroidManifest.xml');
const [open, close] = ['<!-- icons: written by scripts/icons.mjs -->', '<!-- /icons -->'];
const text = readFileSync(manifest, 'utf8');
const [from, to] = [text.indexOf(open), text.indexOf(close)];
if (from < 0 || to < from) throw new Error(`AndroidManifest.xml has no "${open}" block`);
write(manifest, `${text.slice(0, from)}${open}\n${aliases}\n        ${text.slice(to)}`);

console.log(`${icons.length} icons written`);
