import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const temp = mkdtempSync(join(tmpdir(), 'parhelio-icons-'));
const source = readFileSync('app-icon.svg', 'utf8');
const cli = 'node_modules/@tauri-apps/cli/tauri.js';
try {
  // Leave the standard macOS margin around the 824 px tile on a 1024 px canvas.
  const mac = source.replace('viewBox="0 0 128 128"', 'viewBox="-15.534 -15.534 159.068 159.068"');
  if (mac === source) throw new Error('Expected the 128 × 128 Parhelio icon viewBox');
  const macSource = join(temp, 'mac.svg');
  writeFileSync(macSource, mac);
  for (const [platform, svg] of [['desktop', 'app-icon.svg'], ['mac', macSource]]) {
    execFileSync(process.execPath, [cli, 'icon', svg, '-o', join(temp, platform)]);
  }
  for (const file of readdirSync(join(temp, 'desktop'))) {
    if (!/\.(png|ico|icns)$/.test(file)) continue;
    const platform = file === 'icon.icns' ? 'mac' : 'desktop';
    const bytes = readFileSync(join(temp, platform, file));
    const output = join('src-tauri', 'icons', file);
    writeFileSync(output, bytes);
  }
} finally {
  rmSync(temp, { recursive: true, force: true });
}
