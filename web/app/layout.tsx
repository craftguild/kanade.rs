import type { Metadata, Viewport } from "next";
import "./globals.css";
import { I18nProvider } from "@/lib/i18n/provider";
export const metadata: Metadata = {
  applicationName: "kanade.rs",
  description: "RTL-SDR receiver with browser-side Rust/Wasm signal processing",
  manifest: "/manifest.webmanifest",
  icons: {
    icon: { url: "/favicon.png", type: "image/png", sizes: "64x64" },
    apple: "/icons/kanade-maskable-512.png",
  },
};
export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  maximumScale: 1,
  userScalable: false,
  themeColor: "#7c3aed",
};
export default function RootLayout({
  children,
}: Readonly<{ children: React.ReactNode }>) {
  return (
    <html lang="en">
      <body className="m-0 touch-pan-x touch-pan-y bg-[#f7f6fb] font-mono text-[#262039] antialiased">
        <I18nProvider>{children}</I18nProvider>
      </body>
    </html>
  );
}
