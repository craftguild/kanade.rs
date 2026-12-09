import { describe, expect, it } from "vitest";
import { UsbIqBuffer } from "../lib/usb/iq-buffer";

const block = (sequence: number) => ({ sequence, data: new ArrayBuffer(40) });
describe("browser I/Q pacing", () => {
  it("buffers 200 ms, paces samples and refills after an underrun", () => {
    const pool = new UsbIqBuffer(1000);
    for (let i = 0; i < 9; i++) pool.push(block(i));
    expect(pool.take(0)).toBeUndefined();
    pool.push(block(9));
    expect(pool.take(0)?.sequence).toBe(0);
    expect(pool.take(19)).toBeUndefined();
    expect(pool.take(23)?.sequence).toBe(1);
    for (let i = 2; i < 10; i++) expect(pool.take(i * 20)?.sequence).toBe(i);
    expect(pool.take(200)).toBeUndefined();
    for (let i = 10; i < 19; i++) pool.push(block(i));
    expect(pool.take(1000)).toBeUndefined();
    pool.push(block(19));
    expect(pool.take(1000)?.sequence).toBe(10);
  });
  it("bounds backlog and retains sequence gaps for the Wasm discontinuity check", () => {
    const pool = new UsbIqBuffer(1000);
    let discarded = 0;
    for (let i = 0; i < 30; i++) discarded += pool.push(block(i));
    expect(discarded).toBe(10);
    expect(pool.take(0)?.sequence).toBe(10);
    pool.reset(2000);
    for (let i = 30; i < 40; i++) pool.push(block(i));
    expect(pool.take(1000)).toBeUndefined();
  });
});
