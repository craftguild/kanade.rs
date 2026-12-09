import type { Device } from "../types";
import { UiError } from "../i18n/provider";

export const CHOOSE_USB = "webusb:choose";
const filters = [
  { vendorId: 0x0bda, productId: 0x2832 },
  { vendorId: 0x0bda, productId: 0x2838 },
];
const devices = new Map<string, USBDevice>();
const listeners = new Set<() => void>();
const ids = new WeakMap<USBDevice, string>();
export function webUsbSupported() {
  return window.isSecureContext && !!navigator.usb;
}
export function usbId(device: USBDevice) {
  let id = ids.get(device);
  if (!id) {
    id = `webusb:${device.vendorId}:${device.productId}:${device.serialNumber ?? ""}:${idsCounter++}`;
    ids.set(device, id);
  }
  devices.set(id, device);
  return id;
}
let idsCounter = 0;
export function watchUsbDevices(
  next: (devices: Device[]) => void,
  error: (error: unknown) => void,
  chooserLabel: string,
) {
  if (!webUsbSupported()) return () => {};
  let disposed = false;
  const refresh = () => {
    void navigator.usb
      .getDevices()
      .then((found) => {
        if (disposed) return;
        devices.clear();
        const receivers = found
          .filter((device) =>
            filters.some(
              (f) =>
                f.vendorId === device.vendorId &&
                f.productId === device.productId,
            ),
          )
          .map((device) => ({
            id: usbId(device),
            name: device.productName || "RTL-SDR USB receiver",
            serial: device.serialNumber ?? "",
          }));
        next(
          receivers.length
            ? receivers
            : [{ id: CHOOSE_USB, name: chooserLabel, serial: "" }],
        );
      })
      .catch((reason) => {
        if (!disposed) error(reason);
      });
  };
  listeners.add(refresh);
  navigator.usb.addEventListener("connect", refresh);
  navigator.usb.addEventListener("disconnect", refresh);
  refresh();
  return () => {
    disposed = true;
    listeners.delete(refresh);
    navigator.usb.removeEventListener("connect", refresh);
    navigator.usb.removeEventListener("disconnect", refresh);
  };
}
export function chooseUsbDevice(id: string): Promise<USBDevice> {
  const known = devices.get(id);
  const selection = known
    ? Promise.resolve(known)
    : navigator.usb.requestDevice({ filters });
  return selection
    .then((device) => {
      usbId(device);
      listeners.forEach((refresh) => refresh());
      return device;
    })
    .catch((error) => {
      if (error instanceof DOMException && error.name === "NotFoundError")
        throw new UiError("errUsbCancelled");
      throw error;
    });
}
