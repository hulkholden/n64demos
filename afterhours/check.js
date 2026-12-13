// Drive the actual cartridge in n64js. Only controller inputs are written.
// The two repr(C) structs in world.rs let us read back map and pose without
// any debug hooks in the game or any assumption about the IPL stack address.
import assert from 'node:assert/strict';
import { resolve } from 'node:path';

const src = resolve(process.env.N64JS ?? '../../n64js', 'src');
const { createHeadlessEmulator, loadROMFile, runFrames } =
  await import(`${src}/headless/headless_env.js`);

const rom = await loadROMFile('build/AfterHours.z64');
assert.equal(rom.rominfo.rtc, true);
const width = 35, height = 107, cells = width * height;
const stride = 7;
const mapBytes = (cells * stride + 3) & ~3;
let frame = 0, draws = 0, peak = 0, empty = 0, repeats = 0, longest = 0, run = 0;
let audio = 0, loud = 0, quiet = 0, stereo = 0;
const emu = await createHeadlessEmulator(rom, {
  enableCompatibilityHacks: false,
  executeGraphics: true,
  rtcNow: () => Date.UTC(2026, 4, 21, 12, 34, 56),
  onWarning: assert.fail,
  onCheckFailure: assert.fail,
  onGraphicsMode() { draws++; },
  onVerticalBlank(n) {
    const { viRegDevice: vi, aiRegDevice: ai, ram } = emu.hardware;
    const current = vi.dramAddrReg;
    if (current === frame) {
      repeats++;
      longest = Math.max(longest, ++run);
      assert.ok(run < 5, `Frame stalled at VI ${n}`);
    } else {
      run = 0;
    }
    frame = current;
    peak = Math.max(peak, draws);
    draws = 0;
    if (!ai.dmaCount) empty++;
    const address = ai.dmaAddresses[0];
    if (ai.dmaCount && address !== audio) {
      assert.equal(ai.dmaLengths[0], 4000);
      audio = address;
      let max = 0;
      for (let i = 0; i < 4000; i += 4) {
        const l = ram.dataView.getInt16(address + i);
        const r = ram.dataView.getInt16(address + i + 2);
        max = Math.max(max, Math.abs(l), Math.abs(r));
        if (Math.abs(l-r) > 700) stereo++;
      }
      if (n < 60) quiet = Math.max(quiet, max);
      if (n > 60 && n < 220) loud = Math.max(loud, max);
    }
  },
});

const pad = emu.inputs[0];
const ram = emu.hardware.ram;
const dv = ram.dataView;
function advance(n, buttons=0, y=0, x=0) {
  Object.assign(pad, {buttons, stick_x:x, stick_y:y});
  runFrames(emu, n, 20000000 + n*1600000);
}

advance(60);
let pose;
for (let p = mapBytes + 12; p < dv.byteLength - 60; p+=4) {
  if (dv.getFloat32(p) === Math.fround(17.34) &&
      dv.getFloat32(p+4) === Math.fround(1.93) &&
      dv.getUint32(p-8) === 60) pose = p;
}
assert.ok(pose, 'Missing live game state');
const map = pose - 12 - mapBytes;
const seed = () => dv.getUint32(pose-12);
const floor = () => dv.getUint32(pose-4);
const pos = () => [dv.getFloat32(pose),dv.getFloat32(pose+4)];
const index = (x,z) => Math.floor(z)*width+Math.floor(x);
const dir = i => ram.u8[pose+52+i];
const delta = [0,width,-1,1,-width];
const exit = index(17,104);
const itemAt = i => ram.u8[map+stride*i+1];
const memoryAt = i => ram.u8[map+stride*i+6];
function validate() {
  const ids = [];
  let open = 0, corridor = 0;
  for (let i=0; i<cells; i++) {
    if (!ram.u8[map + stride*i]) continue;
    const z = Math.floor(i/width);
    const item = itemAt(i);
    if (item) ids.push(item);
    if (z < 74) {
      assert.ok(!item || item >= 7, 'Early apparition');
      assert.equal(ram.u8[map+stride*i+2],0,'Early high ceiling');
      const solid = j => !ram.u8[map+stride*j];
      open++;
      if ((solid(i-1) && solid(i+1)) || (solid(i-width) && solid(i+width))) corridor++;
    }
    let p = i;
    for (let count=0; p!==exit; count++) {
      assert.ok(count < cells && dir(p) && ram.u8[map+stride*p], `Bad path at ${p}`);
      p += delta[dir(p)];
    }
  }
  assert.deepEqual(ids.sort((a,b)=>a-b),Array.from({length:26},(_,i)=>i+1));
  assert.ok(corridor > open/2, 'Expected mostly narrow corridors');
  let walk = 0;
  for (let i=index(17,2); i!==exit; i+=delta[dir(i)]) {
    assert.ok(itemAt(i)<7,'Furniture obstructs the route');
    if (itemAt(i)===1) assert.ok(walk>100, 'Apparitions appeared too soon');
    walk++;
  }
  console.log(`Route length ${walk} bays, ${corridor}/${open} office tiles between opposite walls.`);
}

validate();
const original = seed();
advance(12,0,0,-22); // Align the initial slight yaw with the central aisle.
advance(16);
advance(12,0x8002); // Keep to one side of the suspended furniture.
const seen = new Set();
let target = index(17,2);
let ticks = 0;
const effects = new Set();
function lookAway(i) {
  const effect = memoryAt(i);
  if (!effect || effects.has(effect) || effect===3) return;
  const before = itemAt(i);
  advance(45); // Face the alcove and let the walk settle.
  assert.equal(memoryAt(i),effect);
  assert.equal(itemAt(i),before);
  advance(21,0,0,80);
  assert.equal(memoryAt(i),effect,'Object changed in view');
  advance(56,0,0,80);
  advance(15);
  assert.equal(memoryAt(i),3,'Missed change behind the player');
  advance(77,0,0,-80);
  advance(25);
  assert.equal(itemAt(i),effect===2?0:before);
  assert.equal(memoryAt(i),3,'Object reset on returning');
  effects.add(effect);
}
while (floor() === 0 && ++ticks < 14000) {
  const [x,z] = pos();
  const i = index(x,z);
  const item = ram.u8[map+stride*i+1];
  if (item) seen.add(item);
  const dx = target%width+(target===exit?0.5:0.19)-x;
  const dz = Math.floor(target/width)+(target===exit?0.87:0.19)-z;
  if (Math.abs(dx)<0.084 && Math.abs(dz)<0.084 && target!==exit) {
    if (dir(target)!==1 && itemAt(target+width)>=7) lookAway(target+width);
    target += delta[dir(target)];
    continue;
  }
  const strafe = Math.abs(dx)>0.052 ? (dx<0 ? 2 : 1) : 0;
  advance(1,0x8000 | strafe | (ticks%300 < 38 ? 0x2000 : 0),
    Math.abs(dz)<0.04 ? 0 : dz>0 ? 80 : -80);
}
assert.equal(floor(),1, `Missed lift, at ${pos()}, target ${target}`);
assert.deepEqual([...seen].sort(),[1,2,3,4,5,6]);
assert.deepEqual([...effects].sort(),[1,2]);
assert.notEqual(seed(),original);
assert.ok(loud > quiet && stereo > 100);
const next = seed();
advance(2,0x1000);
advance(5);
assert.equal(floor(),0);
assert.notEqual(seed(), next);
validate();
const fields = emu.hardware.verticalBlankCount;
const fps = 60*(1-repeats/fields);
console.log(`Checked both look-away effects, traversed all galleries, rode lift and restarted. ${fields} VI fields, ${repeats} repeats, longest ${longest}, ${fps.toFixed(2)} guest fps. Peak ${peak} draws, ${empty} empty AI fields, PCM peaks ${quiet}/${loud}.`);
assert.ok(fps >= 30 && peak > 0);
assert.equal(empty,0);
