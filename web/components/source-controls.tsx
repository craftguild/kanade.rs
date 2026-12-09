"use client";
import type { RadioModel } from "@/lib/use-radio";
import { useI18n } from "@/lib/i18n/provider";
import { NumberField, SelectField, Slider, Toggle } from "./ui/fields";

export default function SourceControls({
  radio,
  locked = false,
}: {
  radio: RadioModel;
  locked?: boolean;
}) {
  const { t } = useI18n();
  const { source, settings, status, busy } = radio;
  const capability = status?.capabilities;
  const rfDisabled = busy || locked || status?.controller === false;
  const configure = (patch: Partial<typeof settings>) =>
    void radio.configure({ ...settings, ...patch });
  const required =
    settings.mode === "wfm"
      ? 256000
      : Math.max(16000, settings.bandwidth * 2.2);
  return (
    <div className="space-y-5">
      {(locked || status?.controller === false) && (
        <p className="text-sm leading-relaxed text-slate-400">
          {t(locked ? "activeReservation" : "sharedSourceControl")}
        </p>
      )}
      <NumberField
        label={t("ppmCorrection")}
        value={source.ppm}
        min={-200}
        max={200}
        disabled={rfDisabled}
        unit="ppm"
        onChange={(ppm) => void radio.configureRf({ ppm })}
      />
      <Toggle
        label={t("tunerAgc")}
        checked={source.gainDb === null}
        disabled={rfDisabled || capability?.tunerAgc === false}
        hint={
          capability?.tunerAgc === false ? t("sourceUnsupported") : undefined
        }
        onChange={(checked) =>
          void radio.configureRf({ gainDb: checked ? null : 25 })
        }
      />
      <Slider
        key={source.gainDb ?? "auto"}
        label={t("gain")}
        value={source.gainDb ?? 25}
        min={0}
        max={49.6}
        step={0.1}
        suffix=" dB"
        disabled={rfDisabled || source.gainDb === null}
        onChange={(gainDb) => void radio.configureRf({ gainDb })}
      />
      <div className="space-y-4 border-t border-slate-100 pt-4">
        <Toggle
          label={t("offsetTuning")}
          checked={settings.offsetMode !== "off"}
          disabled={rfDisabled}
          onChange={(checked) =>
            configure({ offsetMode: checked ? "auto" : "off" })
          }
        />
        <SelectField
          label={t("offsetMode")}
          value={settings.offsetMode}
          disabled={rfDisabled}
          options={[
            { value: "off", label: t("off") },
            { value: "auto", label: t("automatic") },
            { value: "manual", label: t("manual") },
          ]}
          onChange={(value) =>
            configure({ offsetMode: value as typeof settings.offsetMode })
          }
        />
        <NumberField
          label={t("offset")}
          value={
            settings.offsetMode === "auto" && status
              ? status.centerHz - settings.frequency
              : settings.offset
          }
          min={-800000}
          max={800000}
          step={1000}
          disabled={rfDisabled || settings.offsetMode !== "manual"}
          onChange={(offset) => configure({ offset })}
        />
        <SelectField
          label={t("decimation")}
          value={settings.decimation}
          disabled={busy}
          options={[
            { value: 0, label: t("automatic") },
            ...[1, 2, 4, 8, 16, 32, 64, 128].map((value) => ({
              value,
              label: "1 / " + value,
              disabled: source.sampleRateHz / value < required,
            })),
          ]}
          onChange={(value) => configure({ decimation: +value })}
        />
        <Toggle
          label={t("iqCorrection")}
          checked={settings.iqCorrection}
          disabled={busy}
          onChange={(iqCorrection) => configure({ iqCorrection })}
        />
        <Toggle
          label={t("invertIq")}
          checked={settings.invertIq}
          disabled={busy}
          onChange={(invertIq) => configure({ invertIq })}
        />
      </div>
    </div>
  );
}
