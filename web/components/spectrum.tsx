"use client";
import { useEffect, useRef, useState } from "react";
import { AudioLines, Crosshair } from "lucide-react";
import { useI18n } from "@/lib/i18n/provider";
import { Select } from "./ui/fields";
import { IconButton } from "./ui/buttons";
import { formatFrequency } from "@/lib/frequency";
import type { Metrics } from "@/lib/types";
import {
  projectSpectrum,
  spectrumViewport,
  WaterfallRenderer,
} from "@/lib/spectrum-render";
import { usePreferences } from "@/lib/preferences";

interface Props {
  metrics: Metrics | null;
  frequency: number;
  bandwidth: number;
  active: boolean;
  onTune(hz: number): void;
  onCenter(): void;
  busy: boolean;
}
const mhz = (value: number) => (value / 1e6).toFixed(3);
export default function Spectrum({
  metrics,
  frequency,
  bandwidth,
  active,
  onTune,
  onCenter,
  busy,
}: Props) {
  const { t } = useI18n();
  const spectrum = useRef<HTMLCanvasElement>(null);
  const waterfall = useRef<HTMLCanvasElement>(null);
  const waterfallRenderer = useRef(new WaterfallRenderer());
  const { span, centered, update } = usePreferences();
  const [hover, setHover] = useState<{
    frequency: number;
    x: number;
    y: number;
    width: number;
  } | null>(null);
  const [viewportWidth, setViewportWidth] = useState(0);
  useEffect(() => {
    const canvas = spectrum.current;
    if (!canvas) return;
    const observer = new ResizeObserver(([entry]) =>
      setViewportWidth(entry.contentRect.width),
    );
    observer.observe(canvas);
    return () => observer.disconnect();
  }, []);
  const capture = metrics ?? {
    sampleRate: 2_000_000,
    center: frequency + (centered ? 0 : 500_000),
  };
  const {
    center,
    span: visibleSpan,
    left,
  } = spectrumViewport(capture, frequency, span, centered);

  useEffect(() => {
    const top = spectrum.current,
      bottom = waterfall.current;
    if (!top || !bottom) return;
    const width = top.clientWidth;
    const ratio = window.devicePixelRatio || 1;
    for (const canvas of [top, bottom]) {
      const drawingWidth = Math.round(canvas.clientWidth * ratio);
      const drawingHeight = Math.round(canvas.clientHeight * ratio);
      if (canvas.width !== drawingWidth || canvas.height !== drawingHeight) {
        canvas.width = drawingWidth;
        canvas.height = drawingHeight;
      }
    }
    const ctx = top.getContext("2d")!;
    const height = top.clientHeight;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    ctx.clearRect(0, 0, width, height);
    ctx.fillStyle = "#fbfcfe";
    ctx.fillRect(0, 0, width, height);
    ctx.font = '14px "IBM Plex Mono", monospace';
    ctx.textAlign = "left";
    for (let level = -100; level <= 0; level += 20) {
      const y = 14 + ((0 - level) / 110) * (height - 32);
      ctx.strokeStyle = "#e8edf4";
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(width, y);
      ctx.stroke();
      ctx.fillStyle = "#94a3b8";
      ctx.fillText(`${level}`, 8, y - 4);
    }
    const labelWidth = Math.max(
      ctx.measureText(mhz(left)).width,
      ctx.measureText(mhz(left + visibleSpan)).width,
    );
    const divisions = Math.max(
      1,
      Math.min(6, Math.floor(width / (labelWidth * 1.5 + 12))),
    );
    for (let i = 0; i <= divisions; i++) {
      const x = (i / divisions) * width;
      ctx.strokeStyle = "#edf1f7";
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, height);
      ctx.stroke();
      ctx.fillStyle = "#8290a6";
      ctx.textAlign = i === 0 ? "left" : i === divisions ? "right" : "center";
      ctx.fillText(
        mhz(left + (i / divisions) * visibleSpan),
        Math.max(4, Math.min(width - 4, x)),
        height - 6,
      );
    }
    const selectedX = ((frequency - left) / visibleSpan) * width;
    const selectedWidth = (bandwidth / visibleSpan) * width;
    ctx.fillStyle = "rgba(124, 58, 237, 0.07)";
    ctx.fillRect(selectedX - selectedWidth / 2, 0, selectedWidth, height - 22);
    ctx.strokeStyle = "#a78bfa";
    ctx.setLineDash([4, 4]);
    ctx.beginPath();
    ctx.moveTo(selectedX, 0);
    ctx.lineTo(selectedX, height - 22);
    ctx.stroke();
    ctx.setLineDash([]);
    if (metrics) {
      const values = projectSpectrum(metrics, width, left, visibleSpan);
      ctx.beginPath();
      values.forEach((db, x) => {
        const y = 14 + (Math.min(110, Math.max(0, -db)) / 110) * (height - 32);
        if (x === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      });
      ctx.strokeStyle = "#7c3aed";
      ctx.lineWidth = 1.3;
      ctx.stroke();
      ctx.lineTo(width, height - 22);
      ctx.lineTo(0, height - 22);
      ctx.closePath();
      const gradient = ctx.createLinearGradient(0, 0, 0, height);
      gradient.addColorStop(0, "rgba(124,58,237,0.2)");
      gradient.addColorStop(1, "rgba(124,58,237,0.015)");
      ctx.fillStyle = gradient;
      ctx.fill();
    }
    waterfallRenderer.current.draw(bottom, metrics, left, visibleSpan, active);
  }, [metrics, frequency, bandwidth, active, left, visibleSpan, viewportWidth]);

  function position(event: React.MouseEvent<HTMLCanvasElement>) {
    const box = event.currentTarget.getBoundingClientRect();
    return Math.round(
      left + ((event.clientX - box.left) / box.width) * visibleSpan,
    );
  }
  return (
    <section
      className="rounded-md bg-white shadow-sm overflow-hidden"
      aria-label={t("spectrum")}
    >
      <div className="flex flex-wrap items-center justify-between gap-3 p-5">
        <div className="flex items-center gap-3">
          <span className="text-violet-500">
            <AudioLines size={18} />
          </span>
          <h2 className="font-semibold">{t("spectrumTitle")}</h2>
        </div>
        <div className="flex items-center gap-2 text-sm text-slate-400">
          <div className="hidden sm:block">
            <Select
              compact
              label={t("displaySpan")}
              value={span}
              options={[0, 2000000, 1000000, 500000, 100000].map((value) => ({
                value,
                label: value ? value / 1000 + " kHz" : t("fullCapture"),
              }))}
              onChange={(value) => update({ span: +value })}
            />
          </div>
          <IconButton
            aria-label={t("centerFrequency")}
            title={t("centerFrequency")}
            disabled={busy}
            onClick={onCenter}
          >
            <Crosshair size={15} />
          </IconButton>
        </div>
      </div>
      <div className="relative mx-3 overflow-hidden rounded-md border border-slate-100">
        <canvas
          ref={spectrum}
          className="h-60 w-full cursor-crosshair"
          aria-label={t("spectrumHint")}
          data-center={center}
          data-span={visibleSpan}
          onPointerMove={(event) => {
            const box = event.currentTarget.getBoundingClientRect();
            setHover({
              frequency: position(event),
              x: event.clientX - box.left,
              y: event.clientY - box.top,
              width: box.width,
            });
          }}
          onPointerLeave={() => setHover(null)}
          onClick={(event) => {
            if (!busy) onTune(hover?.frequency ?? position(event));
          }}
        />
        {hover && (
          <div
            role="tooltip"
            data-frequency={hover.frequency}
            className="pointer-events-none absolute z-10 whitespace-nowrap rounded-md bg-slate-800 p-1.5 text-sm text-white shadow-md"
            style={{
              left: Math.max(100, Math.min(hover.width - 100, hover.x)),
              top: Math.max(40, hover.y - 12),
              transform: "translate(-50%, -100%)",
            }}
          >
            {hover.frequency < 0 ? "−" : ""}
            {formatFrequency(Math.abs(hover.frequency))} Hz
            <span
              aria-hidden="true"
              className="absolute top-full left-1/2 -ml-1 h-0 w-0 border-x-4 border-t-4 border-x-transparent border-t-slate-800"
            />
          </div>
        )}
        {!metrics && (
          <div className="pointer-events-none absolute inset-0 flex items-center justify-center px-4 text-center text-sm text-slate-400">
            {t("waiting")}
          </div>
        )}
        <span className="absolute right-3 top-3 text-sm text-slate-400">
          dBFS
        </span>
      </div>
      <div className="relative mx-3 mt-3 mb-5 overflow-hidden rounded-md">
        <canvas
          ref={waterfall}
          className="h-44 w-full"
          aria-label={t("waterfall")}
          data-center={center}
        />
        <div className="absolute right-3 top-3 flex items-center gap-2 text-sm text-slate-400">
          {t("weak")}
          <span className="h-1.5 w-20 rounded-full bg-gradient-to-r from-slate-800 via-cyan-500 to-amber-300" />
          {t("strong")}
        </div>
      </div>
    </section>
  );
}
