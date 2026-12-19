// Deterministic independent cases. Usage: node scripts/differential.cjs [count] [first-seed] [standard|snapshots|control]
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const base = path.join(__dirname, '..', 'target');
const ref = path.join(base, 'rendimiento/node_modules/@rekarel/core');
const { compile, World, DumpTypes, KarelNumbers } = require(ref);
const version = require(path.join(ref, 'package.json')).version;
if (version !== '3.1.0-beta.7') throw Error('Unexpected ReKarel version ' + version);
const bin = path.join(base, 'release/examples/differential' + (process.platform === 'win32' ? '.exe' : ''));
const count = Number(process.argv[2] ?? 1000), first = Number(process.argv[3] ?? 1);
if (![count, first].every(n => Number.isSafeInteger(n) && n > 0) || first + count > 2**32)
  throw Error('Expected a positive count and seed in the u32 range');

// Keep the unmodified snapshot stress campaign and a paired control cohort.
// The control replaces only the probes with empty blocks (zero instructions).
const mode = process.argv[4] ?? 'standard';
if (!['standard','snapshots','control'].includes(mode)) throw Error('Unknown campaign');

function random(seed) {
  let state = seed;
  return n => {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return (state >>> 0) % n;
  };
}

const sensors = ['frontIsClear','frontIsBlocked','leftIsClear','leftIsBlocked','rightIsClear',
  'rightIsBlocked','nextToABeeper','notNextToABeeper','anyBeepersInBeeperBag','noBeepersInBeeperBag',
  'facingNorth','facingEast','facingSouth','facingWest','notFacingNorth','notFacingEast',
  'notFacingSouth','notFacingWest'];
const actions = ['move();','turnleft();','pickbeeper();','putbeeper();','snapshot();'];
function generate(seed) {
  const rnd = random(seed), pick = xs => xs[rnd(xs.length)];
  const atom = () => pick(sensors) + '()';
  const num = () => pick([String(rnd(7)), 'currentColumn', 'currentRow', 'pred('+rnd(6)+')',
    'succ('+rnd(5)+','+rnd(3)+')', 'bump('+rnd(6)+',2)']);
  function cond(depth) {
    if (!depth) return atom();
    switch (rnd(7)) {
      case 0: return '!(' + cond(depth-1) + ')';
      case 1: case 2: return '('+cond(depth-1)+pick([' && ',' || '])+cond(depth-1)+')';
      case 3: return '('+num()+pick([' < ',' <= ',' == '])+num()+')';
      case 4: return 'even('+rnd(9)+')';
      case 5: return 'isinfinite('+pick(['beepersOnFloor','beepersInBeeperBag'])+')';
      default: return atom();
    }
  }
  function stmt(depth, loop) {
    if (!depth) return pick(actions);
    switch (rnd(9)) {
      case 0: case 1: return 'if('+cond(2)+'){'+stmt(depth-1,loop)+'}else{'+stmt(depth-1,loop)+'}';
      case 2: return 'while('+cond(1)+'){'+stmt(depth-1,true)+'}';
      case 3: return 'iterate('+num()+'){'+stmt(depth-1,true)+stmt(depth-1,true)+'}';
      case 4: return loop ? pick(['break;','continue;']) : 'walk('+rnd(7)+');';
      case 5: return 'if('+atom()+'){'+stmt(depth-1,loop)+'}';
      default: return pick(actions);
    }
  }
  const special = [
    'iterate('+rnd(80)+'){turnleft();turnleft();}',
    'walk('+rnd(12)+');',
    'if(even('+rnd(12)+'))turnleft();else snapshot();',
    'while(nextToABeeper())pickbeeper();',
    'if('+cond(2)+')move();else putbeeper();',
    'iterate(bump('+rnd(4)+','+rnd(4)+'))turnleft();',
    'iterate(3){if('+atom()+')continue;turnleft();if('+atom()+')break;}',
    'iterate('+pick(['succ(999999999)','pred(pred(0,999999999))','pred(0)'])+')move();',
    'snapshot();'+pick(actions)+'snapshot();',
    'if('+atom()+' && probe())turnleft();',
  ];
  const body = (rnd(3) ? pick(special) : stmt(3,false)) + stmt(3,false) + stmt(2,false);
  return 'import rekarel.globals; import rekarel.debug; class program {\n' +
    'bool even(n){if(iszero(n))return true;else return odd(pred(n));}\n' +
    'bool odd(n){if(iszero(n))return false;else return even(pred(n));}\n' +
    'bool probe(){turnleft();return frontIsClear();}\n' +
    'int bump(a,b){if(a<b)return succ(a);else return b;}\n' +
    'void walk(n){if(iszero(n))return;if(frontIsClear())move();else turnleft();walk(pred(n));}\n' +
    'program(){'+body+'turnoff();}}';
}

function world(seed) {
  const rnd = random((seed ^ 0x9e3779b9) || 1);
  const size = 2+rnd(6), w = new World(size,size);
  w.move(1+rnd(size),1+rnd(size));
  w.rotate(['ESTE','NORTE','OESTE','SUR'][rnd(4)]);
  const pile = () => rnd(19) ? rnd(6) : KarelNumbers.a_infinite;
  w.setBagBuzzers(pile());
  for (let i=1; i<=size; i++) for (let j=1; j<=size; j++) {
    if (!rnd(4)) w.setBuzzers(i,j,pile());
    if (!rnd(7)) w.addWall(i,j,rnd(4));
  }
  for (const flag of Object.values(DumpTypes)) w.setDumps(flag,true);
  w.maxInstructions = 1+rnd(175);
  const limits = ['maxStackSize','maxStackMemory','maxCallSize','maxTurnLeft','maxMove','maxPickBuzzer','maxLeaveBuzzer'];
  if (rnd(2)) w[limits[rnd(limits.length)]] = 1+rnd(7);
  return w;
}
function reference(seed,source) {
  const w=world(seed), input=w.save(), rt=w.runtime;
  rt.load(compile(source)[0]);
  let steps=0;
  while (rt.state.running) {
    if (++steps>50000) throw Error('Reference step guard exceeded');
    rt.next();
  }
  return {input,expected:w.output(),ic:rt.state.ic};
}

let failed=0, passed=0;
const failures = new Map();
const statuses = new Map();
function fail(test,error) {
  failures.set(error,(failures.get(error)||0)+1);
  const dir=path.join(base,'differential',mode);
  fs.mkdirSync(dir,{recursive:true});
  fs.writeFileSync(path.join(dir,test.seed+'.json'),JSON.stringify({...test,error},null,2));
  if (++failed<=5) console.error('seed',test.seed,error);
}
for (let start=first; start<first+count; start+=64) {
  const batch=[];
  for (let seed=start; seed<Math.min(start+64,first+count); seed++) {
    let source=generate(seed);
    if (mode==='control') source=source.replaceAll('snapshot();','{}');
    if (mode==='standard') source=source.replaceAll('snapshot();','turnleft();');
    try { batch.push({seed,source,...reference(seed,source)}); }
    catch(e) {fail({seed,source},'Java reference: '+e.message);}
  }
  if (!batch.length) continue;
  const result=spawnSync(bin,[],{input:batch.map(t=>JSON.stringify(t)).join('\n')+'\n',
    encoding:'utf8',timeout:30000,maxBuffer:16*1024*1024});
  if (result.error || result.status!==0) {
    for (const t of batch) fail(t,String(result.error || result.stderr));
    throw Error('Rust adapter failed in batch starting at '+start);
  }
  const rows=result.stdout.trimEnd().split('\n');
  if (rows.length!==batch.length) throw Error('Incomplete Rust response at '+start);
  for (const [i,test] of batch.entries()) {
    const row=JSON.parse(rows[i]);
    if (row.error && !row.pascal) { fail({...test,row},row.error); continue; }
    try {
      const other=reference(test.seed,row.pascal);
      if (test.expected!==other.expected || test.ic!==other.ic || test.input!==other.input) {
        fail({...test,row,other},'ReKarel Java/Pascal mismatch');
        continue;
      }
    } catch(e) {fail({...test,row},'Pascal reference: '+e.message);continue;}
    if (row.error) { fail({...test,row},row.error); continue; }
    const status=JSON.stringify(row.status);
    statuses.set(status,(statuses.get(status)||0)+1);
    passed++;
  }
}
console.log({version,mode,first,count,passed,failed,failures:Object.fromEntries(failures),statuses:Object.fromEntries(statuses)});
if (failed || passed!==count) process.exitCode=1;
