"use client";
import type { RadioModel } from "@/lib/use-radio";
import { useI18n } from "@/lib/i18n/provider";
import {
  audioModes,
  supportsStereo,
  audioModeLabels,
  modeDefault,
  modes,
  type Mode,
  type AudioMode,
} from "@/lib/types";
import { NumberField, SelectField, Slider, Toggle } from "./ui/fields";

export default function Controls({ radio }: { radio: RadioModel }) {
  const { t } = useI18n();
  const { settings, busy } = radio;
  const configure = (patch: Partial<typeof settings>) =>
    void radio.configure({ ...settings, ...patch });
  const fm = settings.mode === "wfm" || settings.mode === "nfm";
  return (
    <div className="space-y-5">
      <SelectField
        label={t("demodulation")}
        value={settings.mode}
        disabled={busy}
        options={modes.map((value) => ({ value, label: t(value) }))}
        onChange={(value) =>
          configure({
            mode: value as Mode,
            bandwidth: modeDefault[value as Mode],
            decimation: 0,
            squelchMode:
              settings.squelchMode === "noise" &&
              !["wfm", "nfm"].includes(value)
                ? "power"
                : settings.squelchMode,
          })
        }
      />
      <NumberField
        label={t("bandwidth")}
        value={settings.bandwidth}
        min={100}
        max={
          settings.mode === "wfm" || settings.mode === "raw" ? 220000 : 32000
        }
        step={100}
        unit="Hz"
        disabled={busy}
        onChange={(bandwidth) => configure({ bandwidth, decimation: 0 })}
      />
      <SelectField
        label={t("deemphasis")}
        value={settings.emphasis}
        disabled={busy || !fm}
        options={[
          { value: 0, label: t("off") },
          { value: 50, label: "50 µs" },
          { value: 75, label: "75 µs" },
        ]}
        onChange={(value) => configure({ emphasis: +value })}
      />
      <SelectField
        label={t("squelchMode")}
        value={settings.squelchMode}
        disabled={busy}
        options={[
          { value: "off", label: t("off") },
          { value: "power", label: t("power") },
          { value: "noise", label: t("noise"), disabled: !fm },
        ]}
        onChange={(value) =>
          configure({
            squelchMode: value as typeof settings.squelchMode,
            squelch: value === "noise" ? -30 : settings.squelch,
          })
        }
      />
      <Slider
        key={settings.squelch}
        label={t("squelch")}
        value={settings.squelch}
        min={-120}
        max={0}
        step={1}
        suffix=" dB"
        disabled={busy || settings.squelchMode === "off"}
        onChange={(squelch) => configure({ squelch })}
      />
      <div className="space-y-4 border-t border-slate-100 pt-4">
        <Toggle
          label={t("noiseReduction")}
          checked={settings.noiseReduction}
          disabled={busy}
          hint={t("noiseReductionHint")}
          onChange={(noiseReduction) => configure({ noiseReduction })}
        />
        <Toggle
          label={t("highPass")}
          checked={settings.highPass > 0}
          disabled={busy}
          onChange={(checked) => configure({ highPass: checked ? 300 : 0 })}
        />
        <NumberField
          label={t("highPass") + " Hz"}
          value={settings.highPass || 300}
          min={0}
          max={Math.floor(radio.audioRate * 0.45)}
          step={10}
          disabled={busy || !settings.highPass}
          onChange={(highPass) => configure({ highPass })}
        />
        <Toggle
          label={t("lowPass")}
          checked={settings.lowPass > 0}
          disabled={busy}
          onChange={(checked) =>
            configure({
              lowPass: checked ? (settings.mode === "wfm" ? 15000 : 3000) : 0,
            })
          }
        />
        <NumberField
          label={t("lowPass") + " Hz"}
          value={settings.lowPass || (settings.mode === "wfm" ? 15000 : 3000)}
          min={0}
          max={Math.floor(radio.audioRate * 0.45)}
          step={100}
          disabled={busy || !settings.lowPass}
          onChange={(lowPass) => configure({ lowPass })}
        />
        <SelectField
          label={t("audioMode")}
          value={supportsStereo(settings.mode) ? settings.audioMode : "mono"}
          disabled={busy || !supportsStereo(settings.mode)}
          options={audioModes.map((value) => ({
            value,
            label: t(audioModeLabels[value]),
          }))}
          onChange={(value) => configure({ audioMode: value as AudioMode })}
        />
      </div>
      {settings.mode === "raw" && (
        <p className="text-sm leading-relaxed text-slate-400">{t("rawHint")}</p>
      )}
      <div className="border-t border-slate-100 pt-4">
        <Slider
          label={t("volume")}
          value={radio.volume}
          min={0}
          max={1}
          step={0.01}
          scale={100}
          suffix="%"
          live
          onChange={radio.changeVolume}
        />
      </div>
    </div>
  );
}
