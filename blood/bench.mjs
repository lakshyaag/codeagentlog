// Usage: node blood/bench.mjs [decimal MB] [sessions] [runs]
// Measures process startup + full CLI work, not compiler time. No user logs or caches.
import { mkdirSync, mkdtempSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFileSync } from 'node:child_process';
import assert from 'node:assert/strict';

const [mb = 1600, files = 400, runs = 5] = process.argv.slice(2).map(Number);
assert([mb, files, runs].every(x => Number.isSafeInteger(x) && x > 0));
const root = fileURLToPath(new URL('../', import.meta.url));
const bins = [resolve(root, 'target/release/codeagentlog'), resolve(root, 'blood/codeagentlog')];
const home = mkdtempSync(join(tmpdir(), 'codeagentlog-perf-'));
const sessions = join(home, '.pi/agent/sessions/bench');
const project = '/bench/project';
const env = { PATH: process.env.PATH, TZ: 'UTC', HOME: home, NO_COLOR: '1' };
const needle = 'unique-needle-37';
const test = (bin, args) => {
  const start = performance.now();
  const out = execFileSync(bins[bin], ['--no-pager', ...args], {
    env: { ...env, XDG_CACHE_HOME: join(home, `cache-${bin}`) }, cwd: home, encoding: 'utf8', maxBuffer: 32 << 20,
  });
  return { ms: performance.now() - start, out };
};
function generate(i) {
  const id = `bench-${String(i).padStart(6, '0')}`;
  const timestamp = new Date(1750000000000 + i * 60000).toISOString();
  const lines = [JSON.stringify({ type:'session', version:3, id, timestamp, cwd:project })];
  let size = lines[0].length + 1;
  for (let j = 0; j < 2 || size < mb * 1e6 / files; j++) {
    const prompt = j % 16 === 0;
    const text = prompt ? `check ${j} in ${id}` : (i === 0 && j === 1 ? needle : `Response ${j}: `) + 'local data '.repeat(740);
    const message = { role:prompt ? 'user' : 'assistant', content:[{type:'text',text}] };
    const line = JSON.stringify({ type:'message', id:`e${j}`, parentId:j ? `e${j-1}` : null, timestamp, message });
    lines.push(line);
    size += line.length + 1;
  }
  writeFileSync(join(sessions, `${id}.jsonl`), lines.join('\n')+'\n');
  return size;
}
function median(values) {
  const a = values.toSorted((a,b) => a-b);
  return (a[Math.floor(a.length/2)] + a[Math.floor((a.length-1)/2)]) / 2;
}
try {
  mkdirSync(sessions, {recursive:true});
  let total = 0;
  for (let i = 0; i < files; i++) total += generate(i);
  console.log(`${files} sessions, ${(total/1e6).toFixed(1)} MB; ${runs} runs per case (median wall ms); OS file cache not flushed`);
  console.log('binary bytes (Rust/Blood):', bins.map(x => statSync(x).size).join(' / '));
  const cases = [
    ['ls, empty cache', ['ls',project,'--json'], x => JSON.parse(x).total === files],
    ['ls, warm', ['ls',project,'--recent','2'], x => x.includes('last: check')],
    ['tree, warm', ['tree','/bench'], x => x.includes('project') && x.includes(String(files))],
    ['show, tail', ['show','pi:bench-000000','--chat','--tail','3'], x => x.includes('assistant')],
    ['grep, miss', ['grep','no-such-token-931',project], x => x.startsWith('no matches')],
    ['grep, rare hit', ['grep',needle,project,'--json'], x => JSON.parse(x).total_sessions === 1],
    ['grep, folded', ['grep',needle.toUpperCase(),project,'-i','--json'], x => JSON.parse(x).total_sessions === 1],
    // Short patterns cannot use the sampled signature. Exercise raw scans
    // and full parsing; do not measure only the favorable rejection path.
    ['grep, short miss', ['grep','qzx',project], x => x.startsWith('no matches')],
    ['grep, common', ['grep','check',project,'--role','user','--json','--limit','2'], x => JSON.parse(x).total_sessions === files],
  ];
  const results = [];
  for (const [label, args, valid] of cases) {
    const times = [[],[]];
    for (let r=0; r < runs; r++) {
      for (const bin of r%2 ? [1,0] : [0,1]) {
        if (label.includes('empty')) rmSync(join(home,`cache-${bin}`),{recursive:true,force:true});
        const {ms,out} = test(bin,args);
        assert(valid(out), `${label}: invalid result from ${bins[bin]}`);
        times[bin].push(ms);
      }
    }
    const [rust,blood] = times.map(median);
    console.log(`${label.padEnd(18)} rust ${rust.toFixed(1)}  blood ${blood.toFixed(1)}  ratio ${(blood/rust).toFixed(2)}`);
    results.push([label,blood,rust]);
  }
  if (process.env.CHECK_PERF === '1') {
    for (const [label,ms] of results) {
      if (label.endsWith('warm')) assert(ms < 100, `${label} exceeded 100 ms`);
      if (label.startsWith('grep')) assert(ms < 2000, `${label} exceeded 2 s`);
    }
  }
  if (process.env.BEAT_RUST === '1') {
    const slower = results.filter(([,blood,rust]) => blood >= rust).map(([label]) => label);
    assert.equal(slower.length,0,`Blood did not beat Rust: ${slower.join('; ')}`);
  }
} finally { rmSync(home, {recursive:true,force:true}); }
