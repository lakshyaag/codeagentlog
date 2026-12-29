// Compare structured outputs on a private copy of the synthetic inputs, then exercise
// malformed/live lines, cache invalidation, invalid arguments and non-ASCII searches.
import { cpSync, mkdtempSync, readFileSync, appendFileSync, rmSync, readdirSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFileSync, spawnSync } from 'node:child_process';
import assert from 'node:assert/strict';

const root = fileURLToPath(new URL('../',import.meta.url));
const home = mkdtempSync(join(tmpdir(),'codeagentlog-diff-'));
const rust = join(root,'target/release/codeagentlog');
const blood = join(root,'blood/codeagentlog');
const roots = ['pi','claude','codex','cursor'].flatMap(a => ['--root',`${a}=${join(home,a)}`]);
const env = { HOME:home, PATH:process.env.PATH, TZ:'UTC', NO_COLOR:'1', XDG_CACHE_HOME:join(home,'cache') };
function run(bin,args,ok=true) {
  const result = spawnSync(bin,[...roots,...args],{encoding:'utf8',cwd:home,env,timeout:15000});
  assert.ifError(result.error);
  assert.equal(result.signal,null);
  assert.equal(result.status===0,ok,`${bin} ${args.join(' ')}: ${result.stderr}`);
  return result.stdout;
}
function files() {
  return readdirSync(home,{recursive:true}).filter(p => /\.jsonl?$/.test(p)).sort().map(p => [p,readFileSync(join(home,p),'utf8')]);
}
function compare(a,b,at='') {
  if (typeof a==='object' && a && typeof b==='object' && b) {
    assert.equal(Array.isArray(a),Array.isArray(b),at);
    assert.deepEqual(Object.keys(a).sort(),Object.keys(b).sort(),at);
    for (const key of Object.keys(a)) compare(a[key],b[key],`${at}.${key}`);
  } else assert.equal(a,b,at);
}
try {
  cpSync(join(root,'tests/fixtures'),home,{recursive:true});
  for (const [p] of files()) if (p.startsWith('cursor/')) utimesSync(join(home,p),1790850600,1790850600);
  const before = files();
  const commands = [
    'ls /work --children', 'ls /work/proj --here --agent claude', 'tree /work', 'path pi:0199aaaa', 'guide', 'doctor', 'setup',
    'show pi:0199aaaa --all-branches --thinking', 'show pi:0199aaaa --branch e5', 'show claude:1111 --chat --tail 1',
    'show claude:1111', 'show codex:0199cccc-0000-7000-8000-000000000001 --events', 'show cursor:0199dddd',
    'grep walrus /work', 'grep zebras /work -i', 'grep penguins /work --events', 'grep sync /work --role user',
    'export claude:1111','export pi:0199aaaa','export cursor:0199dddd','export codex:0199cccc-0000-7000-8000-000000000001',
  ];
  let failures=0;
  for (const command of commands) {
    const args=['--no-cache','--json',...command.split(' ')];
    try { compare(JSON.parse(run(rust,args)),JSON.parse(run(blood,args)),command); }
    catch(e) { console.error(e.message.slice(0,450)); failures++; }
  }
  assert.deepEqual(files(),before,'fixture files changed');
  assert(!readdirSync(home).includes('cache'),'--no-cache created a cache');
  // Use a database whose name needs URI escaping. Reads must not create sidecars.
  const db=join(home,'Cursor ?#%.vscdb');
  const id='0199dddd-0000-7000-8000-000000000001';
  const composer=JSON.stringify({name:'Immutable test', conversation:[
    {type:1,text:'what happened?',createdAt:'2026-10-01T10:00:01Z'},
    {type:2,text:'done',createdAt:'2026-10-01T10:00:02Z'},
  ]});
  execFileSync('sqlite3',[db,`CREATE TABLE cursorDiskKV(key TEXT PRIMARY KEY,value BLOB);
    INSERT INTO cursorDiskKV VALUES('composerData:${id}', '${composer}');`]);
  env.CODEAGENTLOG_CURSOR_DB=db;
  const dbBefore=readFileSync(db);
  for (const command of ['show','export']) {
    const args=['--no-cache',command,'cursor:0199dddd','--db','--json'];
    if (command==='export') args.push('--no-subagents');
    compare(JSON.parse(run(rust,args)),JSON.parse(run(blood,args)),`${command} --db`);
  }
  assert.deepEqual(readFileSync(db),dbBefore,'Cursor DB changed');
  assert(!readdirSync(home).some(f => f.includes('.vscdb-')),'SQLite sidecar left behind');
  // The parallel metadata and prefilter paths are only selected with 8+ files.
  for (let i=0; i<12; i++) {
    const id=`bulk-${i}`;
    const rows=[{type:'session',id,cwd:'/bulk',timestamp:`2026-10-01T10:00:${String(i).padStart(2,'0')}Z`},
      {type:'message',id:'e1',message:{role:'user',content:`sample ${i}`}}];
    writeFileSync(join(home,'pi/sessions',`${id}.jsonl`),rows.map(row=>JSON.stringify(row)).join('\n')+'\n');
  }
  const searchArgs=['grep','SAMPLE','/bulk','--json','-i'];
  const baseline=JSON.parse(run(rust,['--no-cache',...searchArgs]));
  assert.equal(baseline.total_sessions,12);
  compare(baseline,JSON.parse(run(blood,searchArgs)),'parallel scan');
  compare(baseline,JSON.parse(run(blood,searchArgs)),'warm scan');
  const path=join(home,'pi/sessions/edge.jsonl');
  const turn = (text,id,parentId) => JSON.stringify({type:'message',id,parentId,message:{role:'user',content:text}});
  writeFileSync(path, '{"type":"session","id":"edge","cwd":"/edge"}\nBAD\n'+turn('hello café','n','n').replace('é','\\u00e9')+'\n{"type":');
  const view=()=>JSON.parse(run(blood,['show','pi:edge','--json']));
  assert.equal(view().meta.diagnostics.bad_lines,1);
  assert.equal(view().turns[1].blocks[0].text,'hello café');
  const search=()=>JSON.parse(run(blood,['grep','café','/edge','--json']));
  assert.equal(search().total_sessions,1,'search escaped UTF-8');
  appendFileSync(path,'"message","id":"new","parentId":"n","message":{"role":"user","content":"again"}}\n');
  const latest=JSON.parse(run(blood,['ls','/edge','--json'])).sessions[0].session;
  assert.equal(latest.record_count,3);
  assert.equal(latest.last_prompts.at(-1),'again');
  for (const args of [['show','pi:edge','--turns','bad'],['grep','(','--regex'],['ls','--since','2x'],['path','no-such-session'],['show','pi:edge','--branch','unknown']]) run(blood,args,false);
  assert.equal(failures,0,'differential checks failed');
  run(blood,['export','pi:edge','-o',path],false);
  assert.equal(view().meta.record_count,3);
  console.log(`${commands.length+4} JSON comparisons and robustness checks passed`);
} finally { rmSync(home,{recursive:true,force:true}); }
