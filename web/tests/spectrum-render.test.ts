import { describe, expect, it, vi } from "vitest";
import {
  projectSpectrum,
  spectrumViewport,
  WaterfallRenderer,
} from "../lib/spectrum-render";

const frame = {
  bins: new Float32Array([-120, -5, -120, -30]),
  center: 1000,
  sampleRate: 400,
  epoch: 1,
};
describe("spectrum projection at a new drawing resolution", () => {
  it("preserves RF peaks when narrowing and restores original bins when widening", () => {
    expect([...projectSpectrum(frame, 2, 800, 400)]).toEqual([-5, -30]);
    expect([...projectSpectrum(frame, 4, 800, 400)]).toEqual([
      -120, -5, -120, -30,
    ]);
    expect([...projectSpectrum(frame, 1, 800, 400)]).toEqual([-5]);
    expect([...projectSpectrum(frame, 2, 1000, 200)]).toEqual([-120, -30]);
  });
  it("leaves frequencies outside the captured range empty", () => {
    expect([...projectSpectrum(frame, 2, 600, 200)]).toEqual([-120, -120]);
  });
});

describe("waterfall capture history", () => {
  it("retains rows through Stop and redraws them on resize, clearing only on a new epoch or loss", () => {
    const context = {
      fillStyle: "",
      fillRect: vi.fn(),
      drawImage: vi.fn(),
      putImageData: vi.fn(),
      createImageData: (width: number, height: number) => ({
        width,
        height,
        data: new Uint8ClampedArray(width * height * 4),
      }),
    };
    const canvas = {
      width: 4,
      height: 16,
      dataset: {},
      getContext: () => context,
    } as unknown as HTMLCanvasElement;
    const renderer = new WaterfallRenderer();
    let latest = frame;
    for (let i = 0; i < 6; i++) {
      latest = { ...frame };
      renderer.draw(canvas, latest, 800, 400, true);
    }
    expect(canvas.dataset.historyRows).toBe("6");
    renderer.draw(canvas, latest, 800, 400, false);
    expect(canvas.dataset.historyRows).toBe("6");
    canvas.width = 8;
    renderer.draw(canvas, latest, 800, 400, false);
    expect(canvas.dataset.historyRows).toBe("6");
    const image = context.putImageData.mock.lastCall![0] as ImageData;
    expect([image.width, image.height]).toEqual([8, 12]);
    expect(
      image.data.filter((_, i) => i % 4 === 3).every((alpha) => alpha === 255),
    ).toBe(true);
    latest = { ...frame, epoch: 2 };
    renderer.draw(canvas, latest, 800, 400, true);
    expect(canvas.dataset.historyRows).toBe("1");
    for (let i = 0; i < 20; i++)
      renderer.draw(canvas, { ...latest }, 800, 400, true);
    expect(canvas.dataset.historyRows).toBe("8");
    renderer.draw(canvas, null, 800, 400, false);
    expect(canvas.dataset.historyRows).toBe("0");
  });
});

describe("display window inside the actual capture", () => {
  it("centers exactly where the selected span fits and clamps both capture edges", () => {
    expect(spectrumViewport(frame, 1000, 200, true)).toEqual({
      center: 1000,
      span: 200,
      left: 900,
    });
    expect(spectrumViewport(frame, 800, 200, true)).toEqual({
      center: 900,
      span: 200,
      left: 800,
    });
    expect(spectrumViewport(frame, 1200, 200, true)).toEqual({
      center: 1100,
      span: 200,
      left: 1000,
    });
    expect(spectrumViewport(frame, 800, 400, true)).toEqual({
      center: 1000,
      span: 400,
      left: 800,
    });
  });
  it("never projects missing data after tuning or centering, including full-capture views", () => {
    const capture = { ...frame, bins: new Float32Array(64).fill(-35) };
    for (const frequency of [800, 870, 1000, 1180, 1200]) {
      for (const span of [0, 100, 200, 400, 800]) {
        const view = spectrumViewport(capture, frequency, span, true);
        expect(
          [...projectSpectrum(capture, 913, view.left, view.span)].every(
            (value) => value === -35,
          ),
        ).toBe(true);
      }
    }
  });
});
