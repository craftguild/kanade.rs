"use client";
import { create } from "zustand";
import {
  createJSONStorage,
  persist,
  type StateStorage,
} from "zustand/middleware";

const storage: StateStorage = {
  getItem(name) {
    try {
      return sessionStorage.getItem(name);
    } catch (error) {
      console.warn("kanade: recording session could not be restored", error);
      return null;
    }
  },
  setItem(name, value) {
    try {
      sessionStorage.setItem(name, value);
    } catch (error) {
      console.warn("kanade: recording session could not be saved", error);
    }
  },
  removeItem(name) {
    try {
      sessionStorage.removeItem(name);
    } catch (error) {
      console.warn("kanade: recording session could not be removed", error);
    }
  },
};
type Session = { requestIds: string[]; remember(id: string): void };
export const useRecordingSession = create<Session>()(
  persist(
    (set) => ({
      requestIds: [],
      remember: (id) =>
        set((current) =>
          current.requestIds.includes(id)
            ? current
            : {
                requestIds: [...current.requestIds, id],
              },
        ),
    }),
    {
      name: "kanade.recording.session",
      version: 1,
      skipHydration: true,
      storage: createJSONStorage(() => storage),
      partialize: ({ requestIds }) => ({ requestIds }),
      merge: (saved, current) => {
        const ids = (saved as Partial<Session> | null)?.requestIds;
        return {
          ...current,
          requestIds: Array.isArray(ids)
            ? [
                ...new Set(
                  ids.filter(
                    (id) =>
                      typeof id === "string" &&
                      /^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i.test(id),
                  ),
                ),
              ]
            : [],
        };
      },
    },
  ),
);
