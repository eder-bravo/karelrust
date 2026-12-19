// Compare native execution with the version pinned by output/rendimiento/medir.sh.
// Run after cargo build -p karel-cli --release.
const fs = require('node:fs'), cp = require('node:child_process'), path = require('node:path');
const base = path.join(__dirname, '..', 'target');
const ref = path.join(base,'rendimiento/node_modules/@rekarel/core');
const {compile,World,DumpTypes,KarelNumbers} = require(ref);
const version = require(path.join(ref,'package.json')).version;
if (version !== '3.1.0-beta.7') throw Error('Unexpected ReKarel version '+version);
const tmp = fs.mkdtempSync(path.join(base,'compare-'));
const bin = path.join(base,'release/karel-cli');
let passed=0, failed=0;
function call(...args) {
  const r=cp.spawnSync(bin,args,{cwd:tmp,encoding:'utf8',timeout:5000});
  if (r.status!==0) throw Error(r.stderr || String(r.error));
  return r.stdout;
}
function compare(source,setup=()=>{}) {
  fs.writeFileSync(path.join(tmp,'p.java'),source);
  for(const file of ['p.java','p.pas']){
    try {
      const src=file==='p.java'?source:call('format','p.java','pascal');
      fs.writeFileSync(path.join(tmp,file),src);
      const w=new World(7,7);
      w.rotate('ESTE');
      w.maxInstructions=100000;
      for(const d of Object.values(DumpTypes)) w._dumps[d]=true;
      setup(w);
      fs.writeFileSync(path.join(tmp,'test.in'),w.save());
      const rt=w.runtime;
      rt.load(compile(src)[0]);
      while(rt.state.running)rt.next();
      fs.writeFileSync(path.join(tmp,'test.out'),w.output());
      const r=JSON.parse(call('run',file,'test.in','--expected','test.out','--json'));
      if(r.counters.language_instructions!==rt.state.ic)throw Error('ic '+r.counters.language_instructions+' vs '+rt.state.ic);
      passed++;
    }catch(e){
      failed++;
      if(failed<=8)console.error(file,source.slice(0,105),e.message.slice(0,360));
    }
  }
}
const main=body=>'class program { program(){'+body+'turnoff();} }';
for (const action of ['move();','turnleft();','turnleft();turnleft();move();','putbeeper();','pickbeeper();','iterate(pred(0))move();','iterate(10){iterate(1000)turnleft();}','iterate(5){if(facingEast()) {turnleft();continue;}break;}','while(frontIsClear()){move();continue;}','if(frontIsClear() && !facingNorth()) move();else turnleft();','iterate(succ(999999999)) move();','iterate(pred(pred(0,999999999))) move();'])compare(main(action));
for(const n of [0,1,2,3,5,19,250]){
  compare('class program {void walk(n){if(iszero(n))return;turnleft();walk(pred(n));}program(){walk('+n+');}}');
  compare('class program {bool even(n){if(iszero(n))return iszero(0);else return odd(pred(n));}bool odd(n){if(iszero(n))return iszero(1);else return even(pred(n));}program(){if(even('+n+'))move();}}');
  compare('class program {int f(a,b){if(a < b)return succ(a,2);else return b;}program(){iterate(f('+n+',3))turnleft();}}');
}
for(const cond of ['frontIsClear','frontIsBlocked','leftIsClear','leftIsBlocked','rightIsClear','rightIsBlocked','nextToABeeper','notNextToABeeper','anyBeepersInBeeperBag','noBeepersInBeeperBag','facingNorth','facingEast','facingSouth','facingWest','notFacingNorth','notFacingEast','notFacingSouth','notFacingWest']){
  for(const flag of [false,true])compare(main('if('+cond+'())turnleft();else turnoff();'),w=>{if(flag){w.rotate('NORTE');w.setBuzzers(1,1,3);w.setBagBuzzers(2);w.addWall(1,1,1);}});
}
for(let bits=0;bits<16;bits++){
  compare(main('iterate(4){while(nextToABeeper())pickbeeper();move();}while(anyBeepersInBeeperBag())putbeeper();'),w=>{
    for(let i=0;i<4;i++) if(bits & (1<<i))w.setBuzzers(1,i+1,i+1);
  });
}
compare('import rekarel.globals; '+main('if(isinfinite(beepersInBeeperBag) && currentColumn==currentRow)putbeeper();'),w=>w.setBagBuzzers(KarelNumbers.a_infinite));
compare('import rekarel.debug; '+main('move();snapshot();turnleft();snapshot();'));
for(const limit of [1,2,3,4,5,9,15])compare(main('iterate(3){move();turnleft();}'),w=>w.maxInstructions=limit);
compare(main('iterate(4)move();'),w=>w.maxMove=2);
for(const key of ['maxStackSize','maxStackMemory','maxCallSize'])compare('class program{void f(a,b){f(a,b);}program(){f(1,2);}}',w=>w[key]=key==='maxCallSize'?1:5);
// Both dialects emitted by Rust must also compile in ReKarel. The input
// deliberately uses a local name that collides with a zero-argument function.
for (const src of [
  'class program { int n(){return 3;} int karel_arg_0(){return 1;} int f(n){if(iszero(n))return n();else return n;} program(){iterate(f(0))move();iterate(f(2))turnleft();}}',
  'import rekarel.globals; '+main('if('+ '!'.repeat(40) +'true())iterate(currentColumn())turnleft();'),
  main('if(frontIsClear())'.repeat(40)+'move();'),
]) {
  fs.writeFileSync(path.join(tmp,'input.java'),src);
  compare(call('format','input.java','java'));
}
console.log({version,passed,failed});
if(failed)process.exitCode=1;
fs.rmSync(tmp,{recursive:true,force:true});
