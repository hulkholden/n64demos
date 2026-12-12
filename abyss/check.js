// Exercise an entire cartridge loop in an unmodified n64js checkout.
import assert from 'node:assert/strict';
import { resolve } from 'node:path';

const src = resolve(process.env.N64JS ?? '../../n64js', 'src');
const { calculateIPL3BootState } = await import(`${src}/boot_checksum.js`);
const { getPerformanceProfile, setPerformanceProfiling } = await import(`${src}/debug/performance_profile.js`);
const { createHeadlessEmulator, loadROMFile, runFrames } = await import(`${src}/headless/headless_env.js`);
const { MemoryRegion } = await import(`${src}/memory/memory_region.js`);

const rom = await loadROMFile('build/Abyss.z64');
const boot = calculateIPL3BootState(new MemoryRegion(rom.romBuffer).subRegion(0x40, 0xfc0), 0x3f);
assert.equal(boot.a0, 0xa536);
assert.equal(boot.a1, 0xc0f1d859);
const score = await Bun.file('target/music.pcm').bytes();
const fields = [];
const loop = 3840;
let previousAudio = 0;
let played = 0;

const emulator = await createHeadlessEmulator(rom, {
  enableCompatibilityHacks: false,
  executeGraphics: true,
  onWarning: assert.fail,
  onCheckFailure: assert.fail,
  onGraphicsMode() { assert.fail('Unexpected RDP draw'); },
  onVerticalBlank(n) {
    const { viRegDevice: vi, aiRegDevice: ai, dpcDevice: dp, ram } = emulator.hardware;
    assert.equal(dp.endReg, 0, 'Unexpected DP command list');
    assert.equal(vi.refreshRate, 60);
    assert.equal(vi.bitDepth, 32);
    assert.equal(vi.hWidthReg, 320);
    const addr = vi.dramAddrReg;
    assert.equal(addr, n & 1 ? 0x66000 : 0xb1000, `Missed swap on field ${n}`);
    // A rotating buffer address alone wouldn't detect a repeated picture.
    const pixels = ram.u8.subarray(addr, addr + 320 * 240 * 4);
    const hash = Bun.hash.xxHash64(pixels);
    if (n <= loop) {
      fields.push(hash);
    } else {
      assert.equal(hash, fields[n - loop - 1], `Wrong loop frame on field ${n}`);
    }

    assert.ok(ai.dmaCount > 0, `Empty audio queue on field ${n}`);
    const audio = ai.dmaAddresses[0];
    if (audio !== previousAudio) {
      const offset = played % score.length;
      assert.equal(ai.dmaLengths[0], 6000);
      assert.equal(Buffer.compare(ram.u8.subarray(audio, audio + 6000),
        score.subarray(offset, offset + 6000)), 0, `Wrong audio at byte ${offset}`);
      played += 6000;
      previousAudio = audio;
    }
  },
});

setPerformanceProfiling(true);
emulator.hardware.rsp.setPerformanceProfiling(true);
runFrames(emulator, loop + 60, 6_300_000_000);
assert.equal(new Set(fields).size, loop);
assert.ok(played > score.length, 'Score did not loop');
const profile = getPerformanceProfile();
assert.equal(profile.rspInstructions, 0);
assert.equal(profile.rspTasks, 0);
console.log('Verified 3,840 distinct frames at 60 Hz, the stereo loop and CPU-only rendering.');
