import init, { BrowserReceiver } from "../generated/wasm/kanade_wasm.js";
import {
  EPOCH,
  UNDERRUN,
  PLAYED,
  PEAK,
  resetRing,
  ringViews,
  writePcm,
  type Ring,
} from "../lib/ring";
import type { Settings } from "../lib/types";
import { DisplayFrames } from "../lib/display-frames";

let receiver: BrowserReceiver;
let ring: Ring;
let socket: WebSocket | undefined;
let resets = 0,
  audioDrops = 0,
  pcmFrames = 0;
const displayFrames = new DisplayFrames();
let displaySamples = 0,
  audioRate = 48000;
let enabled = false;

self.onmessage = async ({ data }) => {
  const { id, action } = data;
  try {
    if (action === "displayFps") {
      displayFrames.reset(data.fps);
      return;
    } else if (action === "init") {
      await init({ module_or_path: "/runtime/kanade_wasm_bg.wasm" });
      receiver = new BrowserReceiver(data.audioRate);
      audioRate = data.audioRate;
      ring = ringViews(data.buffer);
      if (data.url) {
        socket = new WebSocket(data.url);
        socket.binaryType = "arraybuffer";
        socket.onmessage = onFrame;
        socket.onerror = () =>
          postMessage({
            type: "error",
            message: "errIqConnection",
          });
        socket.onclose = () => {
          enabled = false;
          resetPlayback();
          postMessage({ type: "closed" });
        };
      } else postMessage({ type: "session", streamId: data.streamId });
    } else if (action === "usbFrame") {
      present(
        receiver.process_iq(
          new Uint8Array(data.data),
          data.sampleRate,
          data.centerHz,
          data.generation,
          BigInt(data.sequence),
        ),
      );
    } else if (action === "settings") {
      const s: Settings = data.settings;
      receiver.configure(
        s.mode,
        s.frequency,
        s.bandwidth,
        s.emphasis,
        s.squelch,
        JSON.stringify({
          audioMode: s.audioMode,
          decimation: s.decimation,
          iqCorrection: s.iqCorrection,
          invertIq: s.invertIq,
          noiseReduction: s.noiseReduction,
          highPass: s.highPass,
          lowPass: s.lowPass,
          squelchMode: s.squelchMode,
        }),
      );
      receiver.expect_generation(data.generation);
      resetPlayback();
    } else if (action === "stop") {
      enabled = false;
      resetPlayback();
    } else if (action === "start") {
      enabled = true;
      resetPlayback();
    } else if (action === "close") {
      socket?.close();
      resetPlayback();
    }
    postMessage({ type: "reply", id });
  } catch (error) {
    postMessage({ type: "reply", id, error: String(error) });
  }
};

function onFrame(event: MessageEvent) {
  if (typeof event.data === "string") {
    const hello = JSON.parse(event.data);
    postMessage({ type: "session", streamId: hello.streamId });
    return;
  }
  try {
    const pcm = receiver.process(new Uint8Array(event.data));
    present(pcm);
  } catch (error) {
    postMessage({ type: "error", message: String(error) });
    socket?.close();
  }
}

function present(pcm: Float32Array) {
  if (receiver.reset_count() !== resets) {
    resetPlayback();
    resets = receiver.reset_count();
  }
  if (enabled) {
    if (!writePcm(ring, pcm)) audioDrops++;
    pcmFrames += pcm.length / 2;
  }
  socket?.send(JSON.stringify({ ack: receiver.last_sequence() }));
  displaySamples += enabled ? pcm.length / 2 : 0;
  // USB completions can contain several IQ frames in a burst. Select FFT
  // windows by audio time, then let the UI present them on its own clock.
  if (
    enabled &&
    pcm.length &&
    displayFrames.due((displaySamples * 1000) / audioRate)
  ) {
    const bins = receiver.spectrum();
    postMessage(
      {
        type: "metrics",
        bins,
        center: receiver.center_hz(),
        sampleRate: receiver.sample_rate(),
        signal: receiver.signal_dbfs(),
        stereo: receiver.stereo_locked(),
        resets,
        underruns: Atomics.load(ring.control, UNDERRUN),
        epoch: Atomics.load(ring.control, EPOCH),
        audioDrops,
        pcmFrames,
        playedFrames: Atomics.load(ring.control, PLAYED) >>> 0,
        audioPeak: Atomics.load(ring.control, PEAK) / 1e6,
      },
      { transfer: [bins.buffer] },
    );
  }
}

function resetPlayback() {
  resetRing(ring);
  displaySamples = 0;
  displayFrames.reset();
}
