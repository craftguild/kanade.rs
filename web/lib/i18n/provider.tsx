"use client";
import { createContext, useContext, useMemo } from "react";
import { en, type MessageKey, type Translator } from "./en";
import { formatFrequency } from "../frequency";
const dictionaries = { en };
export type Locale = keyof typeof dictionaries;
const Context = createContext<{ locale: Locale; t: Translator } | null>(null);
export function I18nProvider({
  children,
  locale = "en",
}: {
  children: React.ReactNode;
  locale?: Locale;
}) {
  const value = useMemo(
    () => ({
      locale,
      t: ((key, values = {}) => {
        const text: string = dictionaries[locale][key] ?? en[key];
        return text.replace(/\{(\w+)\}/g, (_, variable: string) =>
          String(values[variable] ?? `{${variable}}`),
        );
      }) as Translator,
    }),
    [locale],
  );
  return <Context.Provider value={value}>{children}</Context.Provider>;
}
export function useI18n() {
  const context = useContext(Context);
  if (!context) throw new Error("Missing I18nProvider");
  return context;
}
export class UiError extends Error {
  constructor(
    readonly key: MessageKey,
    readonly values: Record<string, string | number> = {},
  ) {
    super(key);
  }
}
export function errorText(value: unknown, t: Translator): string {
  if (value instanceof UiError) return t(value.key, value.values);
  if (typeof Event !== "undefined" && value instanceof Event)
    return t("errConnection");
  const text = value instanceof Error ? value.message : String(value);
  if (Object.hasOwn(en, text)) return t(text as MessageKey);
  const range = text.match(/Shared capture supports (\d+)\.\.(\d+) Hz/);
  if (range)
    return t("errSharedRange", {
      min: formatFrequency(+range[1]),
      max: formatFrequency(+range[2]),
    });
  if (text.includes("RF settings are controlled")) return t("errController");
  if (text.includes("RF settings would move")) return t("errSharedRf");
  if (text.includes("HF reception is not supported")) return t("errHf");
  if (text.includes("RF configuration is outside")) return t("errRf");
  if (text.includes("Invalid DSP configuration")) return t("errDsp");
  if (text === "Connect a receiver first") return t("errDisconnected");
  return text.replace(/\bIQ\b/g, "I/Q");
}
