"use client";
import { create } from "zustand";
import { createJSONStorage, persist } from "zustand/middleware";
import { safeStorage } from "./preferences";
import { defaultEncoding, type Encoding, type View } from "./recording-types";
import { RecordingFormat } from "./recording-types";
interface Preferences {
  view: View;
  encoding: Encoding;
  update(value: Partial<Pick<Preferences, "view" | "encoding">>): void;
}
export const useRecordingPreferences = create<Preferences>()(
  persist(
    (set) => ({
      view: "listen",
      encoding: defaultEncoding,
      update: (value) => set(value),
    }),
    {
      name: "kanade.recording.preferences",
      version: 1,
      skipHydration: true,
      storage: createJSONStorage(() => safeStorage),
      partialize: ({ view, encoding }) => ({ view, encoding }),
      merge: (value, current) => {
        const saved = value as Partial<Preferences> | null;
        const encoding = { ...defaultEncoding, ...saved?.encoding };
        if (
          !Object.values(RecordingFormat).includes(encoding.format) ||
          !["cbr", "abr", "vbr"].includes(encoding.bitrateMode) ||
          ![64, 96, 128, 160, 192, 256, 320].includes(encoding.bitrate) ||
          !Number.isInteger(encoding.quality) ||
          !Number.isInteger(encoding.compression) ||
          encoding.quality < 0 ||
          encoding.quality > 9 ||
          encoding.compression < 0 ||
          encoding.compression > 8
        )
          Object.assign(encoding, defaultEncoding);
        return {
          ...current,
          encoding,
          view: ["listen", "schedules", "recordings"].includes(
            saved?.view ?? "",
          )
            ? saved!.view!
            : "listen",
        };
      },
    },
  ),
);
