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
const version=bin=>execFileSync(bin,['--version'],{encoding:'utf8'}).trim().split(' ')[1];
const rustVersion=version(rust), bloodVersion=version(blood);
function compare(a,b,at='') {
  if (at.endsWith('.extra.codeagentlog.version')) {
    assert.equal(a,rustVersion,at);
    assert.equal(b,bloodVersion,at);
    return;
  }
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
    try {
      const expected=JSON.parse(run(rust,args));
      const actual=JSON.parse(run(blood,args));
      if (command==='guide') {
        const [shared,tips]=actual.guide.split('\n### Search tips (Blood CLI)\n');
        assert(tips.includes('--last-prompts') && tips.includes('--session'));
        actual.guide=shared;
      }
      compare(expected,actual,command);
    }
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
  // v18: no legacy headers. Timestamps, not the lexicographic bubble keys,
  // determine order. Nested IDs, neighboring composers and BLOBs are common.
  const doc={_v:18,fullConversationHeadersOnly:[],headerLog:{version:1}};
  const rows=[
    [`composerData:${id}`,doc],
    [`bubbleId:${id}:a/t:0_tool_1`,{type:2,createdAt:'2026-10-01T10:00:03Z',toolFormerData:{name:'read',toolCallId:'c1',status:'completed',result:'only-in-database'}}],
    [`bubbleId:${id}:z/s:0`,{type:1,createdAt:'2026-10-01T10:00:01Z',text:'first prompt'}],
    [`bubbleId:${id}x:z/s:0`,{type:1,text:'unrelated'}],
  ];
  execFileSync('sqlite3',[db],{input:rows.map(([key,v])=>`INSERT OR REPLACE INTO cursorDiskKV VALUES('${key}',X'${Buffer.from(JSON.stringify(v)).toString('hex')}');`).join('\n')});
  const modernBefore=readFileSync(db);
  const query=(...args)=>JSON.parse(run(blood,['--json',...args]));
  const cursor='cursor:0199dddd';
  assert.deepEqual(query('show',cursor,'--db').turns.map(t=>t.role),['user','assistant','tool']);
  const hit=query('grep','only-in-database','-s',cursor,'--db').sessions[0].hits[0];
  assert.equal(hit.turn,3);
  assert.deepEqual(hit.reveal,['--db']);
  assert.equal(query('grep','only-in-database','--session',cursor).total_sessions,0);
  assert.equal(query('grep','only-in-database','--db','--all').total_sessions,1);
  assert.equal(query('export',cursor,'--db','--no-subagents').steps[1].observation.results[0].content,'only-in-database');
  assert.deepEqual(readFileSync(db),modernBefore);
  // Explicit headers trump both key order and timestamps; missing composers
  // are reported by bulk search rather than silently counted as misses.
  doc.headerLog=[{bubbleId:'a/t:0_tool_1'},{bubbleId:'z/s:0'}];
  execFileSync('sqlite3',[db,`UPDATE cursorDiskKV SET value='${JSON.stringify(doc)}' WHERE key='composerData:${id}';`]);
  assert.deepEqual(query('show',cursor,'--db').turns.map(t=>t.role),['assistant','tool','user']);
  assert(query('grep','only-in-database','--db','--all').skipped_sessions>0);
  assert(!readdirSync(home).some(f => f.includes('.vscdb-')),'SQLite sidecar left behind');
  const pi='pi:0199aaaa';
  assert.deepEqual(query('show',pi,'--head','2','--chat').turns.map(t=>t.idx),[3,4]);
  assert.deepEqual(query('show',pi,'--turns','7,3-5,4').turns.map(t=>t.idx),[3,4,5,7]);
  assert.equal(query('grep','walrus','--session',pi).total_sessions,1);
  assert.equal(query('ls','/work','--last-prompts','2','--limit','1').sessions.length,1);
  const hint=run(blood,['grep','no-such|term']);
  assert(hint.includes('--regex') && hint.includes('--all'));
  // Exercise parallel metadata validation, search and the file signature cutoff.
  for (let i=0; i<72; i++) {
    const id=`bulk-${i}`;
    const rows=[{type:'session',id,cwd:'/bulk',timestamp:new Date(1790848800000+i*1000).toISOString()},
      {type:'message',id:'e1',message:{role:'user',content:`sample ${i}`}},
      {type:'message',id:'e2',parentId:'e1',message:{role:'assistant',content:'x'.repeat(17000+i)+'MixedCase-pattern'}}];
    writeFileSync(join(home,'pi/sessions',`${id}.jsonl`),rows.map(row=>JSON.stringify(row)).join('\n')+'\n');
  }
  const searchArgs=['grep','SAMPLE','/bulk','--json','-i'];
  const baseline=JSON.parse(run(rust,['--no-cache',...searchArgs]));
  assert.equal(baseline.total_sessions,72);
  compare(baseline,JSON.parse(run(blood,searchArgs)),'parallel scan');
  compare(baseline,JSON.parse(run(blood,searchArgs)),'warm scan');
  assert.equal(query('grep','mixedcase-pattern','-i','/bulk').total_sessions,72);
  assert.equal(query('grep','MixedCase-pattern','/bulk').total_sessions,72);
  assert.equal(query('grep','no-such-value','/bulk').total_sessions,0);
  const newest=join(home,'pi/sessions/bulk-0.jsonl');
  appendFileSync(newest,'{"type":"message","id":"e3","parentId":"e2","message":{"role":"user","content":"new-unique-token"}}\n');
  assert.equal(query('grep','new-unique-token','/bulk').total_sessions,1);
  appendFileSync(newest,'{"type":"message","id":"e4","parentId":"e3","message":{"role":"user","content":"asci\\u0069-escaped"}}\n');
  assert.equal(query('grep','ascii-escaped','/bulk').total_sessions,1);
  assert.equal(query('grep','pi session','/bulk').total_sessions,72,'generated event labels');
  assert.equal(query('grep','^sample [0-9]+$','/bulk','--regex').total_sessions,72);
  // Cross a 512 KiB read boundary in an oversized log. Compare the streamed
  // path with explicit session search (which never uses a negative filter).
  const big=join(home,'pi/sessions/oversize.jsonl');
  const header='{"type":"session","id":"oversize","cwd":"/large"}\n';
  const prefix='{"type":"message","id":"e1","message":{"role":"assistant","content":"';
  const pad='x'.repeat(524288-header.length-prefix.length-3);
  writeFileSync(big,header+prefix+pad+'boundary-token'+'z'.repeat(8<<20)+'"}}\n');
  for (const flags of [[],['-i']]) {
    const token=flags.length?'BOUNDARY-token':'boundary-token';
    const direct=query('grep',token,'-s','pi:oversize',...flags);
    assert.equal(direct.total_sessions,1);
    assert.deepEqual(query('grep',token,'/large',...flags),direct);
  }
  assert.equal(query('grep','boundary','/large').total_sessions,1);
  assert.equal(query('grep','absent','/large').total_sessions,0);
  for (const args of [['show',pi,'--head','2','--tail','2'],['show',pi,'--turns','3-1'],
    ['grep','x','--db','-s',pi],['grep','x','-s',pi,'--all'],['grep','x','/work','-s',pi]]) run(blood,args,false);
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
