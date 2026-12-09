"use client";
import { create } from "zustand";
import {
  createJSONStorage,
  persist,
  type StateStorage,
} from "zustand/middleware";
import {
  preferenceDefaults,
  restorePreferences,
  type Preferences,
} from "./preferences-values";

type Store = Preferences & { update(value: Partial<Preferences>): void };
export const safeStorage: StateStorage = {
  getItem(name) {
    try {
      return localStorage.getItem(name);
    } catch (error) {
      console.warn("kanade: saved settings are unavailable", error);
      return null;
    }
  },
  setItem(name, value) {
    try {
      localStorage.setItem(name, value);
    } catch (error) {
      console.warn("kanade: could not save settings", error);
    }
  },
  removeItem(name) {
    try {
      localStorage.removeItem(name);
    } catch (error) {
      console.warn("kanade: could not remove saved settings", error);
    }
  },
};
export const usePreferences = create<Store>()(
  persist(
    (set) => ({
      ...preferenceDefaults,
      update: (value) => set(value),
    }),
    {
      name: "kanade.preferences",
      version: 2,
      skipHydration: true,
      storage: createJSONStorage(() => safeStorage),
      partialize: ({ device, settings, source, volume, span, centered }) => ({
        device,
        settings,
        source,
        volume,
        span,
        centered,
      }),
      merge: (saved, current) => ({ ...current, ...restorePreferences(saved) }),
      migrate: () => preferenceDefaults,
      onRehydrateStorage: () => (_state, error) => {
        if (error)
          console.warn(
            "kanade: could not restore saved settings; using defaults",
            error,
          );
      },
    },
  ),
);
