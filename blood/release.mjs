// Run from any directory. Preparation edits local files only; CI publishes tags.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [command, arg] = process.argv.slice(2);
const read = name => readFileSync(join(import.meta.dirname, name), 'utf8');
const pkg = read('package.blood');
const main = read('main.blood');
const log = read('CHANGELOG');
const version = pkg.match(/^    version: "([^"]+)"$/m)?.[1];
assert(version && main.includes(`priv const APP_VERSION: str = "${version}"`), 'Package and CLI versions must agree');
const preview = /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)-(?:alpha|beta|rc)\.[1-9]\d*$/;
const [intro, pending, latest, ...older] = log.split(/^## /m);
assert(pending?.startsWith('Unreleased\n'), 'Missing ## Unreleased');

if (command === 'prepare') {
  assert(preview.test(arg), 'Expected a preview version, e.g. 0.4.0-alpha.1');
  assert(arg !== version && !log.includes(`## ${arg} `), 'Already prepared');
  const changes = pending.slice('Unreleased'.length).trim();
  assert(changes.startsWith('* '), 'Add release notes to ## Unreleased first');
  const today = new Date().toISOString().slice(0, 10);
  const sections = [intro, 'Unreleased\n\n', `${arg} - ${today}\n\n${changes}\n\n`, latest, ...older];
  const write = (file, value) => writeFileSync(join(import.meta.dirname, file), value);
  write('CHANGELOG', sections.filter(Boolean).join('## ').trimEnd() + '\n');
  write('package.blood', pkg.replace(`version: "${version}"`, `version: "${arg}"`));
  write('main.blood', main.replace(`APP_VERSION: str = "${version}"`, `APP_VERSION: str = "${arg}"`));
  console.log(`Prepared blood-v${arg}. Review the diff and run ./blood/test.sh before committing.`);
} else if (command === 'notes') {
  assert(preview.test(version) && arg === `blood-v${version}`, 'Tag must match the Blood prerelease version');
  assert(latest?.startsWith(`${version} - `), 'Missing release heading; run prepare first');
  const body = latest.slice(latest.indexOf('\n')).trim();
  assert(body.startsWith('* '), 'Missing release notes');
  console.log('Apple Silicon macOS preview. The stable Rust installers are unchanged.\n');
  console.log(body);
  console.log('\nVerify the archive with `shasum -a 256 -c *.tar.gz.sha256` in a clean download directory. Extract it and run `./codeagentlog-blood --version`.');
} else if (command === 'golden') {
  // Change only the expected producer version, never the Rust fixture on disk.
  const cli = execFileSync(join(import.meta.dirname, 'codeagentlog'), ['--version'], { encoding:'utf8' });
  assert.equal(cli.trim(), `codeagentlog ${version} (Blood)`);
  const rust = read('../Cargo.toml').match(/^version = "([^"]+)"$/m)[1];
  const golden = read('../tests/golden/export_claude.txt');
  process.stdout.write(golden.replaceAll(`"version": "${rust}"`, `"version": "${version}"`));
} else {
  throw Error('Usage: node blood/release.mjs prepare VERSION | notes TAG | golden');
}
