// Use the native lifecycle: prepare a complete update, then wait for open tabs.
// No forced takeover, reload, background mutations or mode-specific behavior.
export function registerOfflineAssets(): () => void {
  if (!window.isSecureContext || !("serviceWorker" in navigator))
    return () => {};
  let registration: ServiceWorkerRegistration | undefined;
  let disposed = false;
  const update = () => {
    if (navigator.onLine)
      void registration
        ?.update()
        .catch((error) =>
          console.warn("kanade offline update check failed", error),
        );
  };
  window.addEventListener("online", update);
  void navigator.serviceWorker
    .register("/sw.js", { scope: "/", updateViaCache: "none" })
    .then((value) => {
      registration = value;
      if (!disposed) update();
    })
    .catch((error) => console.warn("kanade offline setup unavailable", error));
  return () => {
    disposed = true;
    window.removeEventListener("online", update);
  };
}
