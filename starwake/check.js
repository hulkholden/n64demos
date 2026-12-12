// Functional cartridge test. The headless renderer executes the RDP packets
// but discards pixels. Check the actual WebGL picture separately in a browser.
import assert from 'node:assert/strict';
import { resolve } from 'node:path';

const src = resolve(process.env.N64JS ?? '../../n64js', 'src');
if (!await Bun.file(`${src}/headless/headless_env.js`).exists()) {
  throw new Error('Provide an n64js checkout with make check N64JS=/path/to/n64js');
}
const { calculateIPL3BootState } = await import(`${src}/boot_checksum.js`);
const { createHeadlessEmulator, loadROMFile, runFrames } = await import(`${src}/headless/headless_env.js`);
const { MemoryRegion } = await import(`${src}/memory/memory_region.js`);

const rom = await loadROMFile('build/Starwake.z64');
const boot = calculateIPL3BootState(new MemoryRegion(rom.romBuffer).subRegion(0x40, 0xfc0), 0x3f);
assert.equal(boot.a0, 0xa536);
assert.equal(boot.a1, 0xc0f1d859);

const music = await Bun.file('target/music.pcm').bytes();
const blockSize = 6000;
let previousBuffer = 0;
let previousAudio = 0;
let played = 0;
let draws = 0;
const emulator = await createHeadlessEmulator(rom, {
  enableCompatibilityHacks: false,
  executeGraphics: true,
  onWarning: assert.fail,
  onCheckFailure: assert.fail,
  onGraphicsMode() { draws++; },
  onVerticalBlank(n) {
    const { viRegDevice: vi, aiRegDevice: ai, ram } = emulator.hardware;
    assert.notEqual(vi.dramAddrReg, previousBuffer, `Repeated framebuffer on field ${n}`);
    previousBuffer = vi.dramAddrReg;
    assert.ok(draws > 0, `No RDP draws on field ${n}`);
    draws = 0;
    assert.ok(ai.dmaCount > 0, `Empty audio queue on field ${n}`);
    const address = ai.dmaAddresses[0];
    if (address !== previousAudio) {
      const offset = played % music.length;
      assert.equal(ai.dmaLengths[0], blockSize);
      assert.equal(Buffer.compare(ram.u8.subarray(address, address + blockSize),
        music.subarray(offset, offset + blockSize)), 0, `Wrong PCM at byte ${offset}`);
      previousAudio = address;
      played += blockSize;
    }
  },
});

runFrames(emulator, 3900, 6_300_000_000);
assert.ok(played > music.length, 'Audio did not loop');
console.log('Verified 3,900 framebuffer swaps and one complete stereo loop.');
