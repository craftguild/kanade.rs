import type { BrowserContext, Page } from "@playwright/test";
import { CONTROL_BYTES, PLAYED } from "../../lib/ring";

type ObservedWindow = Window & { __kanadePlayedControl?: Int32Array };

// Observe the real worklet's shared counter without waiting for a tab's rAF
// or React render. The constructor and audio graph still run unchanged.
export async function observePlayback(context: BrowserContext) {
  await context.addInitScript((controlBytes) => {
    window.AudioWorkletNode = new Proxy(window.AudioWorkletNode, {
      construct(target, args, newTarget) {
        const node = Reflect.construct(target, args, newTarget);
        const options = args[2] as AudioWorkletNodeOptions | undefined;
        const buffer = options?.processorOptions?.buffer;
        if (args[1] === "kanade-pcm" && buffer instanceof SharedArrayBuffer)
          (window as ObservedWindow).__kanadePlayedControl = new Int32Array(
            buffer,
            0,
            controlBytes / Int32Array.BYTES_PER_ELEMENT,
          );
        return node;
      },
    });
  }, CONTROL_BYTES);
  return (page: Page) =>
    page.evaluate((slot) => {
      const control = (window as ObservedWindow).__kanadePlayedControl;
      return control ? Atomics.load(control, slot) >>> 0 : 0;
    }, PLAYED);
}
