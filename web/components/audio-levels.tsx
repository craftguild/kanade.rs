"use client";
import { useEffect, useState } from "react";
import { Sparkles } from "lucide-react";
import type { AudioMeterValues } from "@/lib/audio-meter";
import { useI18n } from "@/lib/i18n/provider";
import { DisplayFrames, watchDisplayFps } from "@/lib/display-frames";

const silence: AudioMeterValues = {
  levels: [0, 0],
  peaks: [0, 0],
  underruns: 0,
  playedFrames: 0,
};
const decibels = (amplitude: number) =>
  Math.min(3, Math.max(-60, 20 * Math.log10(Math.max(1e-6, amplitude))));
const position = (db: number) => ((db + 60) / 63) * 100;

export default function AudioLevels({
  read,
  audioDrops,
}: {
  read(): AudioMeterValues | undefined;
  audioDrops: number;
}) {
  const { t } = useI18n();
  const [values, setValues] = useState(silence);
  useEffect(() => {
    let frame = 0;
    const frames = new DisplayFrames(1);
    const unwatch = watchDisplayFps((fps) => frames.reset(fps));
    function update(now: number) {
      if (frames.due(now)) {
        setValues(read() ?? silence);
      }
      frame = requestAnimationFrame(update);
    }
    frame = requestAnimationFrame(update);
    return () => {
      unwatch();
      cancelAnimationFrame(frame);
    };
  }, [read]);
  return (
    <section
      aria-label={t("audioLevels")}
      data-testid="audio-levels"
      data-played-frames={values.playedFrames}
      data-underruns={values.underruns}
      data-audio-drops={audioDrops}
      className="rounded-md bg-white p-5 shadow-sm"
    >
      <div className="mb-5 flex flex-wrap items-center justify-between gap-2">
        <h2 className="flex items-center gap-3 font-semibold">
          <Sparkles size={18} className="text-violet-500" aria-hidden="true" />
          {t("levelsTitle")}
        </h2>
        <span className="text-sm text-slate-400" title={t("audioLevelHint")}>
          dBFS
        </span>
      </div>
      <div className="space-y-3">
        {(["L", "R"] as const).map((channel, index) => {
          const level = Math.round(decibels(values.levels[index]) * 10) / 10;
          const peak = decibels(values.peaks[index]);
          return (
            <div key={channel} className="flex items-center gap-3">
              <span className="w-3 text-sm text-slate-500" aria-hidden="true">
                {channel}
              </span>
              <div
                role="meter"
                aria-label={t(index === 0 ? "leftLevel" : "rightLevel")}
                aria-valuemin={-60}
                aria-valuemax={3}
                aria-valuenow={level}
                data-peak={values.peaks[index]}
                aria-valuetext={t("audioLevelValue", {
                  level: level.toFixed(1),
                  peak: peak.toFixed(1),
                })}
                className="relative h-3 min-w-0 flex-1 overflow-hidden rounded-sm bg-[linear-gradient(to_right,#22c55e_0%,#22c55e_66.67%,#eab308_76.19%,#f97316_85.71%,#ef4444_95.24%,#ef4444_100%)]"
              >
                <div
                  className="absolute inset-0 origin-right bg-slate-100 transition-transform duration-[17ms] ease-linear motion-reduce:transition-none"
                  style={{ transform: `scaleX(${1 - position(level) / 100})` }}
                />
                <div
                  aria-hidden="true"
                  className="absolute inset-0 transition-transform duration-[17ms] ease-linear motion-reduce:transition-none"
                  style={{ transform: `translateX(${position(peak)}%)` }}
                >
                  <span className="absolute inset-y-0 -left-px w-0.5 bg-slate-700" />
                </div>
              </div>
              <span className="w-12 text-right text-sm tabular-nums text-slate-500">
                {values.levels[index] > 0 ? level.toFixed(1) : "−∞"}
              </span>
            </div>
          );
        })}
      </div>
      <div
        aria-hidden="true"
        className="relative ml-6 mr-15 mt-2 h-5 text-sm tabular-nums text-slate-400"
      >
        {[-60, -48, -36, -24, -12, 0].map((value) => (
          <span
            key={value}
            className="absolute -translate-x-1/2"
            style={{ left: `${position(value)}%` }}
          >
            {value}
          </span>
        ))}
      </div>
    </section>
  );
}
