export function formatFrequency(hz: number): string {
  return String(hz)
    .padStart(12, "0")
    .replace(/\B(?=(\d{3})+(?!\d))/g, ".");
}

export function parseFrequency(text: string): number {
  const value = text.trim();
  return /^(?:\d+|\d{1,3}(?:\.\d{3})+)$/.test(value)
    ? Number(value.replaceAll(".", ""))
    : NaN;
}
