import type { Metrics } from "./types";

type Frame = Pick<Metrics, "bins" | "center" | "sampleRate" | "epoch">;

export function spectrumViewport(
  frame: Pick<Frame, "center" | "sampleRate">,
  frequency: number,
  requestedSpan: number,
  centered: boolean,
) {
  const span = Math.min(requestedSpan || frame.sampleRate, frame.sampleRate);
  const margin = (frame.sampleRate - span) / 2;
  const preferred =
    centered || span < frame.sampleRate ? frequency : frame.center;
  const center = Math.max(
    frame.center - margin,
    Math.min(frame.center + margin, preferred),
  );
  return { center, span, left: center - span / 2 };
}

export function projectSpectrum(
  frame: Frame,
  width: number,
  left: number,
  span: number,
) {
  const values = new Float32Array(Math.ceil(width));
  for (let x = 0; x < values.length; x++) {
    const start = Math.floor(
      ((left + (x / width) * span - frame.center) / frame.sampleRate + 0.5) *
        frame.bins.length,
    );
    const end = Math.max(
      start + 1,
      Math.ceil(
        ((left + ((x + 1) / width) * span - frame.center) / frame.sampleRate +
          0.5) *
          frame.bins.length,
      ),
    );
    let value = -120;
    for (let i = Math.max(0, start); i < Math.min(frame.bins.length, end); i++)
      value = Math.max(value, frame.bins[i]);
    values[x] = value;
  }
  return values;
}

const stops = [
  [12, 24, 46],
  [30, 61, 105],
  [23, 132, 169],
  [90, 211, 204],
  [253, 216, 122],
];
const colors = new Uint8ClampedArray(256 * 3);
for (let i = 0; i < 256; i++) {
  const position = (i / 255) * (stops.length - 1);
  const index = Math.min(stops.length - 2, Math.floor(position));
  for (let channel = 0; channel < 3; channel++)
    colors[i * 3 + channel] =
      stops[index][channel] +
      (position - index) * (stops[index + 1][channel] - stops[index][channel]);
}

export class WaterfallRenderer {
  private frames: Frame[] = [];
  private last: Frame | undefined;
  private epoch: number | undefined;
  private view = "";

  draw(
    canvas: HTMLCanvasElement,
    frame: Frame | null,
    left: number,
    span: number,
    active: boolean,
  ) {
    const { width, height } = canvas;
    if (!width || height < 2) return;
    const context = canvas.getContext("2d")!;
    let reset = false;
    if (!frame || frame.epoch !== this.epoch) {
      this.frames = [];
      this.last = undefined;
      this.epoch = frame?.epoch;
      reset = true;
    }
    const view = `${left}:${span}:${width}:${height}`;
    const repaint = reset || this.view !== view;
    this.view = view;
    let appended = false;
    if (frame && active && frame !== this.last) {
      this.frames.unshift(frame);
      this.last = frame;
      appended = true;
    }
    this.frames.length = Math.min(
      this.frames.length,
      512,
      Math.floor(height / 2),
    );
    canvas.dataset.historyRows = String(this.frames.length);
    if (repaint) {
      context.fillStyle = "#101d36";
      context.fillRect(0, 0, width, height);
      if (this.frames.length) {
        const image = context.createImageData(width, this.frames.length * 2);
        this.frames.forEach((row, index) =>
          this.row(image, index, row, left, span),
        );
        context.putImageData(image, 0, 0);
      }
    } else if (appended) {
      context.drawImage(
        canvas,
        0,
        0,
        width,
        height - 2,
        0,
        2,
        width,
        height - 2,
      );
      const image = context.createImageData(width, 2);
      this.row(image, 0, this.frames[0], left, span);
      context.putImageData(image, 0, 0);
    }
  }

  private row(
    image: ImageData,
    index: number,
    frame: Frame,
    left: number,
    span: number,
  ) {
    const values = projectSpectrum(frame, image.width, left, span);
    const base = index * 2 * image.width * 4;
    for (let x = 0; x < image.width; x++) {
      const color =
        Math.round(Math.max(0, Math.min(1, (values[x] + 95) / 80)) * 255) * 3;
      const pixel = base + x * 4;
      image.data[pixel] = colors[color];
      image.data[pixel + 1] = colors[color + 1];
      image.data[pixel + 2] = colors[color + 2];
      image.data[pixel + 3] = 255;
    }
    image.data.copyWithin(base + image.width * 4, base, base + image.width * 4);
  }
}
