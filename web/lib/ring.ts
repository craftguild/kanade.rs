export const CONTROL_BYTES = 64;
export const READ = 0,
  WRITE = 1,
  EPOCH = 2,
  UNDERRUN = 3;
export const PLAYED = 4,
  PEAK = 5;
export const LEVEL_LEFT = 6,
  LEVEL_RIGHT = 7,
  PEAK_LEFT = 8,
  PEAK_RIGHT = 9;
export interface Ring {
  control: Int32Array;
  samples: Float32Array;
  capacity: number;
}
export function ringViews(buffer: SharedArrayBuffer): Ring {
  return {
    control: new Int32Array(buffer, 0, CONTROL_BYTES / 4),
    samples: new Float32Array(buffer, CONTROL_BYTES),
    capacity: (buffer.byteLength - CONTROL_BYTES) / 8,
  };
}
export function resetRing(ring: Ring) {
  Atomics.add(ring.control, EPOCH, 1);
}
export function writePcm(ring: Ring, pcm: Float32Array): boolean {
  const read = Atomics.load(ring.control, READ) >>> 0;
  const write = Atomics.load(ring.control, WRITE) >>> 0;
  const count = pcm.length / 2;
  const modulus = ring.capacity * 2;
  if (((write - read + modulus) % modulus) + count > ring.capacity) {
    resetRing(ring);
    return false;
  }
  for (let i = 0; i < count; i++) {
    const offset = ((write + i) % ring.capacity) * 2;
    ring.samples[offset] = pcm[i * 2];
    ring.samples[offset + 1] = pcm[i * 2 + 1];
  }
  Atomics.store(ring.control, WRITE, (write + count) % modulus);
  return true;
}
