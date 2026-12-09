import type { Page } from "@playwright/test";
import type { Receiver } from "../../lib/types";

export function observeReceiver(page: Page) {
  let latest: Receiver | undefined;
  page.on("websocket", (socket) => {
    if (!socket.url().endsWith("/graphql")) return;
    socket.on("framereceived", ({ payload }) => {
      if (typeof payload !== "string") return;
      const message = JSON.parse(payload);
      const receiver = message.payload?.data?.receiverEvents;
      if (receiver) latest = receiver;
    });
  });
  return () => latest;
}
