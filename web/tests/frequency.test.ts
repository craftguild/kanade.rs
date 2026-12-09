import { describe, expect, it } from "vitest";
import { formatFrequency, parseFrequency } from "../lib/frequency";

describe("integer-Hz frequency entry", () => {
  it("keeps twelve digits and four groups from kHz through GHz", () => {
    for (const [hz, display] of [
      [100000, "000.000.100.000"],
      [80000000, "000.080.000.000"],
      [1000000000, "001.000.000.000"],
      [1766000000, "001.766.000.000"],
    ] as const) {
      expect(formatFrequency(hz)).toBe(display);
      expect(parseFrequency(display)).toBe(hz);
    }
  });

  it("accepts ungrouped Hz and trims surrounding whitespace", () => {
    expect(parseFrequency(" 1000000000 ")).toBe(1000000000);
    expect(parseFrequency("000080000001")).toBe(80000001);
  });

  it("rejects decimal fractions and incomplete or ambiguous groups", () => {
    for (const text of ["", "1.5", "80 MHz", "-1", "1e9", "1..000", "12.34"])
      expect(parseFrequency(text)).toBeNaN();
  });
});
