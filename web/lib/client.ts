import { UiError } from "./i18n/provider";
import { createClient, type Client } from "graphql-ws";
import {
  CONTROL_BYTES,
  EPOCH,
  LEVEL_LEFT,
  LEVEL_RIGHT,
  PEAK_LEFT,
  PEAK_RIGHT,
  UNDERRUN,
  PLAYED,
  ringViews,
  type Ring,
} from "./ring";
import type { AudioMeterValues } from "./audio-meter";
import { DisplayFrames, watchDisplayFps } from "./display-frames";
import { DisplayBuffer } from "./display-buffer";
import { WebUsbSource } from "./usb/source";
import {
  receiverFields,
  type Device,
  type Metrics,
  type Receiver,
  type Rf,
  type Settings,
} from "./types";

export async function graphql<T>(
  query: string,
  variables: Record<string, unknown> = {},
): Promise<T> {
  const response = await fetch("/graphql", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ query, variables }),
  });
  if (!response.ok) throw new UiError("errApi", { status: response.status });
  const result = await response.json();
  if (result.errors?.length)
    throw new Error(
      result.errors
        .map((error: { message: string }) => error.message)
        .join(" / "),
    );
  return result.data;
}
export function watchDevices(
  next: (devices: Device[]) => void,
  error: (error: unknown) => void,
) {
  const client = createClient({
    url: `${location.protocol === "https:" ? "wss:" : "ws:"}//${location.host}/graphql`,
    retryAttempts: 3,
  });
  const unsubscribe = client.subscribe<{ deviceEvents: Device[] }>(
    { query: "subscription { deviceEvents { id name serial } }" },
    {
      next: (result) => {
        if (result.errors?.length)
          error(
            new Error(result.errors.map((item) => item.message).join(" / ")),
          );
        else if (result.data) next(result.data.deviceEvents);
      },
      error,
      complete: () => {},
    },
  );
  return () => {
    unsubscribe();
    void client.dispose();
  };
}

type Handlers = {
  status(value: Receiver): void;
  metrics(value: Metrics): void;
  error(message: unknown): void;
  closed(): void;
};
export class RadioClient {
  private usb?: WebUsbSource;
  private worker?: Worker;
  private audio?: AudioContext;
  private gain?: GainNode;
  private ring?: Ring;
  private display = new DisplayBuffer();
  private displayFrames = new DisplayFrames(1);
  private unwatchDisplayFps?: () => void;
  private animation: number | undefined;
  private subscription?: Client;
  private unsubscribe?: () => void;
  private closing?: Promise<void>;
  private nextRequest = 0;
  private pending = new Map<
    number,
    {
      resolve(): void;
      reject(error: Error): void;
      timer: ReturnType<typeof setTimeout>;
    }
  >();
  streamId = "";
  get outputRate() {
    return this.audio?.sampleRate ?? 48000;
  }
  constructor(
    private handlers: Handlers,
    device?: Promise<USBDevice>,
  ) {
    if (device)
      this.usb = new WebUsbSource(
        device,
        handlers.status,
        (frame) => this.send("usbFrame", frame, [frame.data]),
        (error) => {
          handlers.closed();
          handlers.error(error);
        },
      );
  }

  async open() {
    if (!crossOriginIsolated || typeof SharedArrayBuffer === "undefined")
      throw new Error("errIsolated");
    this.audio = new AudioContext({ latencyHint: "interactive" });
    const resume = this.audio.resume();
    const buffer = new SharedArrayBuffer(
      CONTROL_BYTES + Math.ceil(this.audio.sampleRate * 0.5) * 8,
    );
    this.ring = ringViews(buffer);
    await this.audio.audioWorklet.addModule("/runtime/pcm-worklet.js");
    const node = new AudioWorkletNode(this.audio, "kanade-pcm", {
      numberOfInputs: 0,
      numberOfOutputs: 1,
      outputChannelCount: [2],
      processorOptions: { buffer },
    });
    this.gain = this.audio.createGain();
    this.gain.gain.value = 0.65;
    node.connect(this.gain).connect(this.audio.destination);
    await resume;
    this.worker = new Worker("/runtime/dsp-worker.js", { type: "module" });
    this.unwatchDisplayFps = watchDisplayFps((fps) => {
      this.resetDisplay(fps);
      this.worker?.postMessage({ action: "displayFps", fps });
    });
    const session = new Promise<void>((resolve, reject) => {
      const timer = setTimeout(
        () => reject(new Error("errConnectTimeout")),
        10_000,
      );
      this.worker!.onmessage = ({ data }) => {
        if (data.type === "session") {
          this.streamId = data.streamId;
          clearTimeout(timer);
          resolve();
        } else if (data.type === "reply") {
          const pending = this.pending.get(data.id);
          if (pending) {
            clearTimeout(pending.timer);
            this.pending.delete(data.id);
            if (data.error) pending.reject(new Error(data.error));
            else pending.resolve();
          }
        } else if (data.type === "metrics") this.queueDisplay(data);
        else if (data.type === "error") {
          clearTimeout(timer);
          reject(new Error(data.message));
          this.handlers.error(data.message);
        } else if (data.type === "closed") {
          clearTimeout(timer);
          reject(new Error("errClosed"));
          this.handlers.closed();
        }
      };
      this.worker!.onerror = (event) => {
        clearTimeout(timer);
        reject(new Error(event.message));
        this.handlers.error(event.message);
      };
    });
    await Promise.all([
      this.send("init", {
        buffer,
        audioRate: this.audio.sampleRate,
        url: this.usb
          ? undefined
          : `${location.protocol === "https:" ? "wss:" : "ws:"}//${location.host}/stream/iq`,
        streamId: this.usb?.streamId,
      }),
      session,
    ]);
    if (this.usb) return;
    this.subscription = createClient({
      url: `${location.protocol === "https:" ? "wss:" : "ws:"}//${location.host}/graphql`,
      retryAttempts: 3,
    });
    this.unsubscribe = this.subscription.subscribe<{
      receiverEvents: Receiver;
    }>(
      {
        query: `subscription($streamId: String!) { receiverEvents(streamId: $streamId) { ${receiverFields} } }`,
        variables: { streamId: this.streamId },
      },
      {
        next: (result) => {
          if (result.data) this.handlers.status(result.data.receiverEvents);
        },
        error: (error) =>
          this.handlers.error(
            new UiError("errStatus", { message: String(error) }),
          ),
        complete: () => {},
      },
    );
  }
  async operation(
    name:
      | "connectReceiver"
      | "startReceiver"
      | "stopReceiver"
      | "centerReceiver"
      | "disconnectReceiver",
    deviceId?: string,
  ) {
    if (name === "startReceiver" || name === "stopReceiver")
      this.resetDisplay();
    if (name === "startReceiver") await this.send("start");
    if (name === "stopReceiver") await this.send("stop");
    if (this.usb) return this.usb.operation(name);
    const extra = deviceId === undefined ? "" : ", $deviceId: String!";
    const arg = deviceId === undefined ? "" : ", deviceId: $deviceId";
    const data = await graphql<Record<string, Receiver>>(
      `mutation($streamId: String!${extra}) { ${name}(streamId: $streamId${arg}) { ${receiverFields} } }`,
      { streamId: this.streamId, deviceId },
    );
    this.handlers.status(data[name]);
    if (name === "stopReceiver") await this.send("stop");
    return data[name];
  }
  async tune(settings: Settings): Promise<Receiver> {
    if (this.usb) return this.usb.tune(settings);
    const data = await graphql<{ tuneReceiver: Receiver }>(
      `mutation($streamId: String!, $channel: ChannelConfig!) { tuneReceiver(streamId: $streamId, channel: $channel) { ${receiverFields} } }`,
      {
        streamId: this.streamId,
        channel: {
          frequencyHz: settings.frequency,
          bandwidthHz: settings.bandwidth,
        },
      },
    );
    this.handlers.status(data.tuneReceiver);
    return data.tuneReceiver;
  }
  async configure(rf: Rf): Promise<Receiver> {
    if (this.usb) return this.usb.configure(rf);
    const data = await graphql<{ configureReceiver: Receiver }>(
      `mutation($streamId: String!, $config: RfConfig!) { configureReceiver(streamId: $streamId, config: $config) { ${receiverFields} } }`,
      { streamId: this.streamId, config: rf },
    );
    this.handlers.status(data.configureReceiver);
    return data.configureReceiver;
  }
  settings(settings: Settings, generation: number) {
    this.resetDisplay();
    return this.send("settings", { settings, generation });
  }
  volume(value: number) {
    if (this.gain && this.audio)
      this.gain.gain.setTargetAtTime(value, this.audio.currentTime, 0.02);
  }
  readAudioLevels(): AudioMeterValues {
    const value = (slot: number) =>
      this.ring ? Atomics.load(this.ring.control, slot) / 1e6 : 0;
    return {
      levels: [value(LEVEL_LEFT), value(LEVEL_RIGHT)],
      peaks: [value(PEAK_LEFT), value(PEAK_RIGHT)],
      underruns: this.ring ? Atomics.load(this.ring.control, UNDERRUN) : 0,
      playedFrames: this.ring
        ? Atomics.load(this.ring.control, PLAYED) >>> 0
        : 0,
    };
  }
  close() {
    return (this.closing ??= this.dispose());
  }
  private async dispose() {
    this.unwatchDisplayFps?.();
    this.resetDisplay();
    const usb = this.usb?.close();
    this.unsubscribe?.();
    this.worker?.postMessage({ action: "close" });
    this.worker?.terminate();
    this.worker = undefined;
    for (const p of this.pending.values()) {
      clearTimeout(p.timer);
      p.reject(new Error("Receiver closed"));
    }
    this.pending.clear();
    const audio = this.audio;
    this.audio = undefined;
    this.ring = undefined;
    await Promise.all([usb, this.subscription?.dispose(), audio?.close()]);
  }
  private queueDisplay(frame: Metrics) {
    if (!this.ring || frame.epoch !== Atomics.load(this.ring.control, EPOCH))
      return;
    this.display.push(frame);
    if (this.animation === undefined)
      this.animation = requestAnimationFrame(this.presentDisplay);
  }
  private presentDisplay = (now: number) => {
    this.animation = undefined;
    if (!this.ring) return;
    if (this.displayFrames.due(now)) {
      const frame = this.display.take(Atomics.load(this.ring.control, EPOCH));
      if (frame) this.handlers.metrics(frame);
    }
    if (this.display.length)
      this.animation = requestAnimationFrame(this.presentDisplay);
  };
  private resetDisplay(fps?: number) {
    if (this.animation !== undefined) cancelAnimationFrame(this.animation);
    this.animation = undefined;
    this.display.clear();
    this.displayFrames.reset(fps);
  }
  private send(
    action: string,
    data: Record<string, unknown> = {},
    transfer: Transferable[] = [],
  ) {
    return new Promise<void>((resolve, reject) => {
      if (!this.worker) {
        reject(new Error("errWorker"));
        return;
      }
      const id = ++this.nextRequest;
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error("errResponse"));
      }, 10_000);
      this.pending.set(id, { resolve, reject, timer });
      this.worker.postMessage({ id, action, ...data }, transfer);
    });
  }
}
