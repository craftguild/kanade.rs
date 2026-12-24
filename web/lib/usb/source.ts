import type { RtlDevice, SampleBlock } from "@jtarrio/webrtlsdr/rtlsdr.js";
import {
  defaultRf,
  defaultSettings,
  type Receiver,
  type Rf,
  type Settings,
} from "../types";
import { UsbIqBuffer } from "./iq-buffer";
import { UiError } from "../i18n/provider";

export type UsbFrame = {
  data: ArrayBuffer;
  sequence: number;
  generation: number;
  sampleRate: number;
  centerHz: number;
};
const USB_BLOCK_SAMPLES = 32768;
const USB_READ_AHEAD = 2;
const delay = (ms: number) =>
  new Promise<void>((resolve) => setTimeout(resolve, ms));
async function openDevice(device: USBDevice): Promise<RtlDevice> {
  const { RTL2832U } = await import("@jtarrio/webrtlsdr/rtlsdr.js");
  await device.open();
  if (!device.configuration) await device.selectConfiguration(1);
  try {
    return await RTL2832U.open(device);
  } catch (error) {
    // The pinned WebUSB driver wraps interface-claim errors with this message.
    if (
      error instanceof Error &&
      error.message ===
        "Could not connect to the RTL-SDR stick. Are you using it in another application?"
    ) {
      throw new UiError("errUsbClaim", {
        reason:
          error.cause instanceof Error
            ? error.cause.message
            : String(error.cause ?? error.message),
      });
    }
    throw error;
  }
}
export class WebUsbSource {
  readonly streamId = crypto.randomUUID();
  private device?: USBDevice;
  private rtl?: RtlDevice;
  private rf = { ...defaultRf };
  private tuning = { ...defaultSettings };
  private generation = 0;
  private sequence = 0;
  private token = 0;
  private reading?: Promise<void>;
  private feeding?: Promise<void>;
  private pool = new UsbIqBuffer(defaultRf.sampleRateHz);
  private active = false;
  private revision = 0;
  private receivedBytes = 0;
  private droppedBlocks = 0;
  private state = "disconnected";
  private lastStats = 0;
  private closing?: Promise<void>;
  private history: Receiver["history"] = [];
  constructor(
    private selection: Promise<USBDevice>,
    private publish: (snapshot: Receiver) => void,
    private feed: (frame: UsbFrame) => Promise<void>,
    private error: (error: unknown) => void,
    private open = openDevice,
  ) {
    this.history.push({
      id: ++this.revision,
      from: null,
      to: "disconnected",
      at: new Date().toISOString(),
      reason: "session_created",
    });
    void this.selection.catch(() => {});
  }
  snapshot(): Receiver {
    return {
      ...this.rf,
      streamId: this.streamId,
      revision: this.revision,
      state: this.state,
      generation: this.generation,
      controller: true,
      recordingLocked: false,
      suspensionReason: null,
      subscriberCount: this.active ? 1 : 0,
      tuningMinHz: 28_800_000,
      tuningMaxHz: 1_766_000_000,
      error: null,
      receivedBytes: this.receivedBytes,
      droppedBlocks: this.droppedBlocks,
      history: [...this.history],
      tuner: "RTL2832U / WebUSB",
      supportsHf: false,
      capabilities: { tunerAgc: true, maxSampleRateHz: null },
    };
  }
  private transition(to: string, reason: string) {
    if (this.state === to && this.history.length) return;
    const from = this.history.length ? this.state : null;
    this.state = to;
    this.history.push({
      id: ++this.revision,
      from,
      to,
      at: new Date().toISOString(),
      reason,
    });
    if (this.history.length > 32) this.history.shift();
    this.publish(this.snapshot());
  }
  private changed() {
    this.revision++;
    this.publish(this.snapshot());
  }
  async operation(name: string) {
    if (name === "connectReceiver") {
      this.transition("connecting", "connect_requested");
      try {
        this.device = await this.selection;
        this.rtl = await this.open(this.device);
        this.rf.sampleRateHz = Math.round(
          await this.rtl.setSampleRate(defaultRf.sampleRateHz),
        );
        this.transition("ready", "usb_connected");
      } catch (error) {
        await this.close();
        throw error;
      }
    } else if (name === "startReceiver") {
      await this.resume();
    } else if (name === "stopReceiver") {
      this.transition("stopping", "stop_requested");
      await this.pause();
      this.transition("ready", "reception_stopped");
    } else if (name === "disconnectReceiver") {
      await this.close();
    } else if (name === "centerReceiver") {
      return this.configure({ ...this.rf, centerHz: this.tuning.frequency });
    }
    return this.snapshot();
  }
  async tune(settings: Settings) {
    if (settings.frequency < 28_800_000 || settings.frequency > 1_766_000_000)
      throw new UiError("errUsbFrequency");
    const half = this.rf.sampleRateHz * 0.44;
    this.tuning = settings;
    if (
      Math.abs(settings.frequency - this.rf.centerHz) + settings.bandwidth / 2 >
      half
    )
      return this.configure({
        ...this.rf,
        centerHz: Math.min(
          1_766_000_000,
          settings.frequency +
            Math.min(this.rf.sampleRateHz / 4, half - settings.bandwidth / 2),
        ),
      });
    return this.snapshot();
  }
  async configure(rf: Rf) {
    if (!this.rtl) throw new UiError("errDisconnected");
    const running = this.active;
    try {
      await this.pause();
      this.transition("configuring", "configuration_requested");
      await this.rtl.setFrequencyCorrection(rf.ppm);
      await this.rtl.setGain(rf.gainDb);
      const sampleRateHz = Math.round(
        await this.rtl.setSampleRate(defaultRf.sampleRateHz),
      );
      const centerHz = Math.round(
        await this.rtl.setCenterFrequency(rf.centerHz),
      );
      this.rf = { ...rf, sampleRateHz, centerHz };
      this.generation++;
      this.pool.reset(sampleRateHz);
      this.transition("ready", "configuration_applied");
      if (running) await this.resume();
      return this.snapshot();
    } catch (error) {
      this.transition("error", "configuration_failed");
      await this.close();
      throw error;
    }
  }
  private async resume() {
    if (!this.rtl || this.active) return;
    await this.rtl.resetBuffer();
    this.pool.reset(this.rf.sampleRateHz);
    this.generation++;
    this.active = true;
    const token = ++this.token;
    this.transition("receiving", "reception_started");
    this.reading = this.read(token);
    this.feeding = this.pace(token);
  }
  private async pause() {
    this.active = false;
    this.token++;
    let timer: ReturnType<typeof setTimeout> | undefined;
    try {
      await Promise.race([
        Promise.all([this.reading, this.feeding]),
        new Promise<never>((_, reject) => {
          timer = setTimeout(() => {
            void this.device?.close().catch(this.error);
            reject(new UiError("errUsbReadTimeout"));
          }, 3000);
        }),
      ]);
    } finally {
      clearTimeout(timer);
    }
    this.pool.reset();
  }
  private async read(token: number) {
    const rtl = this.rtl!;
    const pending: Promise<SampleBlock>[] = [];
    const enqueue = () => {
      const reading = rtl.readSamples(USB_BLOCK_SAMPLES);
      // Observe every failure immediately, even if an earlier read is pending.
      // Closing the device releases the other outstanding transfers.
      void reading.catch((error) => this.fail(error, token));
      pending.push(reading);
    };
    try {
      for (let i = 0; i < USB_READ_AHEAD; i++) enqueue();
      while (this.active && token === this.token) {
        const block = await pending.shift()!;
        if (!this.active || token !== this.token) break;
        enqueue();
        if (!block.data.byteLength || block.data.byteLength % 2)
          throw new Error("Invalid USB I/Q block");
        this.receivedBytes += block.data.byteLength;
        this.droppedBlocks += this.pool.push({
          data: block.data,
          sequence: this.sequence++,
        });
        if (performance.now() - this.lastStats >= 200) {
          this.lastStats = performance.now();
          this.changed();
        }
      }
    } catch (error) {
      this.fail(error, token);
    } finally {
      // RF changes must wait for all old-generation reads to finish.
      await Promise.allSettled(pending);
    }
  }
  private async pace(token: number) {
    try {
      while (this.active && token === this.token) {
        const block = this.pool.take(performance.now());
        if (block)
          await this.feed({
            ...block,
            generation: this.generation,
            sampleRate: this.rf.sampleRateHz,
            centerHz: this.rf.centerHz,
          });
        else await delay(4);
      }
    } catch (error) {
      this.fail(error, token);
    }
  }
  private fail(error: unknown, token: number) {
    if (token !== this.token) return;
    this.active = false;
    this.token++;
    this.transition("error", "hardware_failure");
    this.error(error);
    void this.close().catch(this.error);
  }
  close() {
    return (this.closing ??= this.dispose());
  }
  private async dispose() {
    this.active = false;
    this.token++;
    const device = this.device;
    const rtl = this.rtl;
    this.device = undefined;
    this.rtl = undefined;
    try {
      if (rtl && device?.opened) await rtl.close();
    } finally {
      if (device?.opened) await device.close();
      this.pool.reset();
      this.transition("disconnected", "disconnect_requested");
    }
  }
}
