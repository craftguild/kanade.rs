import type { Page } from "@playwright/test";

export async function enterFrequency(page: Page, hz: string) {
  await page
    .getByRole("button", { name: "Edit frequency", exact: true })
    .click();
  const input = page.getByRole("textbox", {
    name: "Frequency Hz",
    exact: true,
  });
  await input.fill(hz);
  await input.press("Enter");
}
