export function keepScreenAwake() {
  const wakeLock = navigator.wakeLock;
  if (!wakeLock) return;

  let current: Promise<WakeLockSentinel> | undefined;
  function acquire() {
    if (current || document.visibilityState !== "visible") return;
    const request = wakeLock.request("screen");
    current = request;
    const forget = () => {
      if (current === request) current = undefined;
    };
    void request.then(
      (lock) => {
        if (lock.released) forget();
        else lock.addEventListener("release", forget, { once: true });
      },
      (error) => {
        forget();
        console.debug("kanade: screen wake lock unavailable", error);
      },
    );
  }

  function release() {
    // Stop can arrive before the browser grants the lock.
    const request = current;
    current = undefined;
    void request?.then((lock) => lock.release()).catch(() => {});
  }

  function visibilityChanged() {
    if (document.visibilityState === "visible") acquire();
    else release();
  }
  document.addEventListener("visibilitychange", visibilityChanged);
  window.addEventListener("pagehide", release);
  window.addEventListener("pageshow", acquire);
  acquire();
  return () => {
    document.removeEventListener("visibilitychange", visibilityChanged);
    window.removeEventListener("pagehide", release);
    window.removeEventListener("pageshow", acquire);
    release();
  };
}
