// Run from any directory. Preparation edits local files only; CI publishes v* tags.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [command, arg] = process.argv.slice(2);
const read = name => readFileSync(join(import.meta.dirname, name), 'utf8');
const pkg = read('package.blood');
const main = read('main.blood');
const log = read('CHANGELOG');
const version = pkg.match(/^    version: "([^"]+)"$/m)?.[1];
assert(version && main.includes(`priv const APP_VERSION: str = "${version}"`), 'Package and CLI versions must agree');
const semver = /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-(?:alpha|beta|rc)\.[1-9]\d*)?$/;
const [intro, pending, latest, ...older] = log.split(/^## /m);
assert(pending?.startsWith('Unreleased\n'), 'Missing ## Unreleased');

if (command === 'prepare') {
  assert(semver.test(arg), 'Expected a semantic version, e.g. 0.4.0 or 0.4.1-rc.1');
  assert(arg !== version && !log.includes(`## ${arg} `), 'Already prepared');
  const changes = pending.slice('Unreleased'.length).trim();
  assert(changes.startsWith('* '), 'Add release notes to ## Unreleased first');
  const today = new Date().toISOString().slice(0, 10);
  const sections = [intro, 'Unreleased\n\n', `${arg} - ${today}\n\n${changes}\n\n`, latest, ...older];
  const write = (file, value) => writeFileSync(join(import.meta.dirname, file), value);
  write('CHANGELOG', sections.filter(Boolean).join('## ').trimEnd() + '\n');
  write('package.blood', pkg.replace(`version: "${version}"`, `version: "${arg}"`));
  write('main.blood', main.replace(`APP_VERSION: str = "${version}"`, `APP_VERSION: str = "${arg}"`));
  console.log(`Prepared v${arg}. Review the diff and run ./test.sh before committing.`);
} else if (command === 'notes') {
  assert(semver.test(version) && arg === `v${version}`, 'Tag must match package.blood version (vX.Y.Z)');
  assert(latest?.startsWith(`${version} - `), 'Missing release heading; run prepare first');
  const body = latest.slice(latest.indexOf('\n')).trim();
  assert(body.startsWith('* '), 'Missing release notes');
  console.log(body);
  console.log('\n### Install\n');
  console.log('macOS (Apple Silicon) and Linux (x86_64):');
  console.log('```sh');
  console.log('curl -fsSL https://github.com/lakshyaag/codeagentlog/releases/latest/download/codeagentlog-installer.sh | sh');
  console.log('```\n');
  console.log('Windows (x86_64 PowerShell):');
  console.log('```powershell');
  console.log('powershell -ExecutionPolicy Bypass -c "irm https://github.com/lakshyaag/codeagentlog/releases/latest/download/codeagentlog-installer.ps1 | iex"');
  console.log('```');
} else {
  throw Error('Usage: node release.mjs prepare VERSION | notes TAG');
}
