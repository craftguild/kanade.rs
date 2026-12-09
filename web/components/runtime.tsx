"use client";
import { useEffect, useState } from "react";
import { Usb } from "lucide-react";
import { useI18n } from "@/lib/i18n/provider";
import { webUsbSupported } from "@/lib/usb/devices";
import { loadRuntimeConfig } from "@/lib/runtime-config";
import { registerOfflineAssets } from "@/lib/offline";
import Workbench from "./workbench";

export default function Runtime() {
  const { t } = useI18n();
  const [standalone, setStandalone] = useState<boolean | null>(null);
  const [error, setError] = useState(false);
  useEffect(registerOfflineAssets, []);
  useEffect(() => {
    const controller = new AbortController();
    void loadRuntimeConfig(controller.signal)
      .then((config) => {
        if (!controller.signal.aborted) setStandalone(config.standalone);
      })
      .catch(() => {
        if (!controller.signal.aborted) setError(true);
      });
    return () => controller.abort();
  }, []);
  if (error)
    return (
      <>
        <title>kanade.rs</title>
        <p role="alert" className="p-5 text-sm text-amber-800">
          {t("errRuntime")}
        </p>
      </>
    );
  if (standalone === null) return <title>kanade.rs</title>;
  const unsupported = standalone && !webUsbSupported();
  return (
    <>
      <div inert={unsupported} aria-hidden={unsupported || undefined}>
        <Workbench standalone={standalone} />
      </div>
      {unsupported && (
        <div
          role="alert"
          data-testid="unsupported-browser"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-8 text-center text-white backdrop-blur-md"
        >
          <div className="max-w-lg">
            <Usb size={48} aria-hidden="true" className="mx-auto mb-6" />
            <h2 className="text-xl font-medium">{t("unsupportedBrowser")}</h2>
            <p className="mt-4 text-sm leading-relaxed text-white/85">
              {t("chromeRequired")}
            </p>
          </div>
        </div>
      )}
    </>
  );
}
