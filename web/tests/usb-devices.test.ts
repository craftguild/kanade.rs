import { afterEach, expect, it, vi } from "vitest";
import { watchUsbDevices, CHOOSE_USB } from "../lib/usb/devices";

afterEach(() => vi.unstubAllGlobals());
it("replaces the chooser with authorized receivers and restores it on removal", async () => {
  const receiver = {
    vendorId: 0x0bda,
    productId: 0x2838,
    productName: "USB receiver",
    serialNumber: "test",
  } as USBDevice;
  let devices: USBDevice[] = [];
  const usb = Object.assign(new EventTarget(), {
    getDevices: async () => devices,
  });
  vi.stubGlobal("window", { isSecureContext: true });
  vi.stubGlobal("navigator", { usb });
  const next = vi.fn(),
    error = vi.fn();
  const stop = watchUsbDevices(next, error, "Select a USB receiver…");
  try {
    await vi.waitFor(() =>
      expect(next).toHaveBeenLastCalledWith([
        { id: CHOOSE_USB, name: "Select a USB receiver…", serial: "" },
      ]),
    );
    devices = [receiver];
    usb.dispatchEvent(new Event("connect"));
    await vi.waitFor(() =>
      expect(next).toHaveBeenLastCalledWith([
        {
          id: expect.stringMatching(/^webusb:/),
          name: "USB receiver",
          serial: "test",
        },
      ]),
    );
    devices = [];
    usb.dispatchEvent(new Event("disconnect"));
    await vi.waitFor(() =>
      expect(next).toHaveBeenLastCalledWith([
        { id: CHOOSE_USB, name: "Select a USB receiver…", serial: "" },
      ]),
    );
    expect(error).not.toHaveBeenCalled();
  } finally {
    stop();
  }
});
