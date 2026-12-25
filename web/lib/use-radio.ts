"use client";
import { useCallback, useEffect, useRef, useState } from "react";
import { watchDevices, RadioClient } from "./client";
import { chooseUsbDevice, usbId, watchUsbDevices } from "./usb/devices";
import { useI18n } from "./i18n/provider";
import { UiError } from "./i18n/provider";
import { usePreferences } from "./preferences";
import { keepScreenAwake } from "./screen-wake-lock";
import {
  MIN_FREQUENCY_HZ,
  MAX_FREQUENCY_HZ,
  defaultRf,
  defaultSettings,
  rfFields,
  type Device,
  type Metrics,
  type Receiver,
  type Rf,
  type Settings,
} from "./types";

export function useRadio(standalone = false) {
  const { t } = useI18n();
  const [audioRate, setAudioRate] = useState(48000);
  const [devices, setDevices] = useState<Device[]>([]);
  const { device, settings, source, volume, update } = usePreferences();
  const [hydrated, setHydrated] = useState(false);
  const [active, setActive] = useState(false);
  const setDevice = (device: string) => update({ device });
  const setSettings = (settings: Settings) => update({ settings });
  const setSource = (source: Rf) => update({ source });
  const setVolume = (volume: number) => update({ volume });
  const [status, setStatus] = useState<Receiver | null>(null),
    [metrics, setMetrics] = useState<Metrics | null>(null);
  const receiving = active && status?.state === "receiving";
  useEffect(() => (receiving ? keepScreenAwake() : undefined), [receiving]);
  const [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>("");
  const client = useRef<RadioClient | null>(null),
    current = useRef<Receiver | null>(null),
    operation = useRef(false),
    appliedGeneration = useRef(-1);
  const readAudioLevels = useCallback(
    () => client.current?.readAudioLevels(),
    [],
  );
  const selected = useRef(defaultSettings),
    selectedSource = useRef(defaultRf);
  const syncDsp = useCallback(
    async (value: Settings, connection: RadioClient, generation: number) => {
      if (client.current !== connection) return;
      const latest = current.current;
      const expected = Math.max(generation, latest?.generation ?? generation);
      appliedGeneration.current = expected;
      try {
        await connection.settings(value, expected);
      } catch (error) {
        appliedGeneration.current = -1;
        throw error;
      }
    },
    [],
  );
  const updateStatus = useCallback(
    (snapshot: Receiver) => {
      const previous = current.current;
      if (
        previous?.streamId === snapshot.streamId &&
        snapshot.revision < previous.revision
      )
        return;
      current.current = snapshot;
      setStatus(snapshot);
      if (["error", "disconnected"].includes(snapshot.state)) setActive(false);
      if (snapshot.error) setError(snapshot.error);
      const connection = client.current;
      if (
        connection &&
        snapshot.state === "receiving" &&
        !operation.current &&
        appliedGeneration.current !== snapshot.generation
      )
        void syncDsp(selected.current, connection, snapshot.generation).catch(
          setError,
        );
    },
    [syncDsp],
  );
  useEffect(() => {
    let disposed = false;
    let unsubscribe = () => {};
    void usePreferences.persist.rehydrate().then(() => {
      if (disposed) return;
      const preferences = usePreferences.getState();
      selected.current = preferences.settings;
      selectedSource.current = preferences.source;
      setHydrated(true);
      unsubscribe = (
        standalone
          ? (
              next: (devices: Device[]) => void,
              error: (error: unknown) => void,
            ) => watchUsbDevices(next, error, t("chooseUsbReceiver"))
          : watchDevices
      )(
        (found) => {
          if (!disposed) {
            setDevices(found);
            const previous = usePreferences.getState().device;
            if (!found.some((item) => item.id === previous) && found.length)
              usePreferences.getState().update({ device: found[0].id });
          }
        },
        (error) => {
          if (!disposed) setError(error);
        },
      );
    });
    return () => {
      disposed = true;
      unsubscribe();
      void client.current?.close();
      client.current = null;
    };
  }, [standalone, t]);
  async function perform(action: () => Promise<void>) {
    if (operation.current) return;
    operation.current = true;
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (error) {
      setError(error);
    } finally {
      const snapshot = current.current,
        connection = client.current;
      if (
        snapshot?.state === "receiving" &&
        connection &&
        appliedGeneration.current !== snapshot.generation
      ) {
        try {
          await syncDsp(selected.current, connection, snapshot.generation);
        } catch (error) {
          setError(error);
        }
      }
      operation.current = false;
      setBusy(false);
    }
  }
  function commitSource(value: Rf) {
    selectedSource.current = rfFields(value);
    setSource(selectedSource.current);
  }
  function rfFor(value: Settings, rf = selectedSource.current): Rf {
    const offset =
      value.offsetMode === "off"
        ? 0
        : value.offsetMode === "auto"
          ? rf.sampleRateHz / 4
          : value.offset;
    if (
      !Number.isFinite(offset) ||
      Math.abs(offset) + value.bandwidth / 2 > rf.sampleRateHz * 0.44
    )
      throw new UiError("errRf");
    const center = Math.round(value.frequency + offset);
    return {
      ...rf,
      centerHz:
        value.offsetMode === "auto"
          ? Math.min(MAX_FREQUENCY_HZ, Math.max(MIN_FREQUENCY_HZ, center))
          : center,
    };
  }
  async function apply(
    value: Settings,
    patch?: Partial<Rf>,
    connection = client.current!,
    center = false,
  ) {
    let snapshot = await connection.tune(value);
    try {
      if (patch) {
        if (!snapshot.controller) throw new UiError("errController");
        snapshot = await connection.configure({
          ...rfFields(snapshot),
          ...patch,
        });
      }
      if (center) snapshot = await connection.operation("centerReceiver");
      await syncDsp(value, connection, snapshot.generation);
      commitSource(current.current ?? snapshot);
      return snapshot;
    } catch (error) {
      try {
        const restored = await connection.tune(selected.current);
        await syncDsp(selected.current, connection, restored.generation);
      } catch {
        void connection.close().catch(setError);
      }
      throw error;
    }
  }
  async function start() {
    if (!device) throw new UiError("errNoDevice");
    const usb = standalone
      ? chooseUsbDevice(device).then((selected) => {
          update({ device: usbId(selected) });
          return selected;
        })
      : undefined;
    const desiredSource = selectedSource.current;
    const old = client.current;
    client.current = null;
    if (old) await old.close();
    current.current = null;
    setStatus(null);
    setMetrics(null);
    setActive(false);
    appliedGeneration.current = -1;
    const connection = new RadioClient(
      {
        status: (snapshot) => {
          if (client.current === connection) updateStatus(snapshot);
        },
        metrics: (value) => {
          if (client.current === connection) setMetrics(value);
        },
        error: (error) => {
          if (client.current === connection) setError(error);
        },
        closed: () => {
          if (client.current === connection) {
            client.current = null;
            current.current = null;
            setStatus(null);
            setMetrics(null);
            setActive(false);
            setError(new UiError("errClosed"));
            void connection.close().catch(setError);
          }
        },
      },
      usb,
    );
    client.current = connection;
    try {
      await connection.open();
      setAudioRate(connection.outputRate);
      const snapshot = await connection.operation("connectReceiver", device);
      const patch = snapshot.controller
        ? {
            gainDb: desiredSource.gainDb,
            ppm: desiredSource.ppm,
            ...(selected.current.offsetMode !== "auto"
              ? { centerHz: rfFor(selected.current, snapshot).centerHz }
              : {}),
          }
        : undefined;
      await apply(
        selected.current,
        patch,
        connection,
        usePreferences.getState().centered &&
          selected.current.offsetMode === "auto",
      );
      connection.volume(volume);
      const started = await connection.operation("startReceiver");
      await syncDsp(selected.current, connection, started.generation);
      setActive(true);
    } catch (error) {
      client.current = null;
      current.current = null;
      setStatus(null);
      await connection.close();
      throw error;
    }
  }
  async function stop() {
    const connection = client.current;
    try {
      if (connection && current.current) {
        await connection.operation("stopReceiver");
        await connection.operation("disconnectReceiver");
      }
    } finally {
      client.current = null;
      current.current = null;
      setStatus(null);
      setActive(false);
      await connection?.close();
    }
  }
  function toggle() {
    return perform(() => (active ? stop() : start()));
  }
  function configure(next: Settings, center = false) {
    return perform(async () => {
      if (next.squelchMode === "noise" && !["wfm", "nfm"].includes(next.mode))
        next = { ...next, squelchMode: "power" };
      if (
        !Number.isInteger(next.frequency) ||
        next.frequency < MIN_FREQUENCY_HZ ||
        next.frequency > MAX_FREQUENCY_HZ
      )
        throw new UiError("errFrequency", {
          min: MIN_FREQUENCY_HZ,
          max: MAX_FREQUENCY_HZ,
        });
      const snapshot = current.current;
      if (client.current && snapshot) {
        const offsetChanged =
          next.offsetMode !== selected.current.offsetMode ||
          next.offset !== selected.current.offset;
        const patch =
          snapshot.controller &&
          next.offsetMode !== "auto" &&
          (offsetChanged || next.frequency !== selected.current.frequency)
            ? { centerHz: rfFor(next, snapshot).centerHz }
            : undefined;
        if (offsetChanged && !snapshot.controller)
          throw new UiError("errController");
        await apply(
          next,
          patch,
          client.current,
          center ||
            (next.frequency !== selected.current.frequency &&
              next.offsetMode === "auto" &&
              usePreferences.getState().centered),
        );
      }
      selected.current = next;
      setSettings(next);
      if (center) update({ centered: true });
    });
  }
  function center() {
    return perform(async () => {
      const connection = client.current;
      if (connection && current.current) {
        const snapshot = await connection.operation("centerReceiver");
        await syncDsp(selected.current, connection, snapshot.generation);
        commitSource(current.current ?? snapshot);
      }
      update({ centered: true });
    });
  }
  function configureRf(patch: Partial<Rf>) {
    return perform(async () => {
      const next = {
        ...rfFields(current.current ?? selectedSource.current),
        ...patch,
      };
      if (
        !Number.isInteger(next.ppm) ||
        Math.abs(next.ppm) > 200 ||
        (next.gainDb !== null &&
          (!Number.isFinite(next.gainDb) ||
            next.gainDb < 0 ||
            next.gainDb > 49.6))
      )
        throw new UiError("errRf");
      if (client.current && current.current)
        await apply(selected.current, patch);
      else commitSource(next);
    });
  }
  function changeVolume(value: number) {
    setVolume(value);
    client.current?.volume(value);
  }
  return {
    readAudioLevels,
    audioRate,
    devices,
    device,
    setDevice,
    status,
    active,
    metrics,
    settings,
    source: status ? rfFields(status) : source,
    volume,
    busy: busy || !hydrated,
    error,
    toggle,
    configure,
    center,
    configureRf,
    changeVolume,
    dismissError: () => setError(""),
  };
}
export type RadioModel = ReturnType<typeof useRadio>;
