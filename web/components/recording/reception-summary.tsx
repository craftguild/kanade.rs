import { useI18n } from "@/lib/i18n/provider";
import { formatFrequency } from "@/lib/frequency";
import { audioModeLabels, type Mode } from "@/lib/types";
import type { RecordRequest } from "@/lib/recording-types";

export function ReceptionSummary({ value }: { value: RecordRequest }) {
  const { t } = useI18n();
  const settings = value.tuning;
  const enabled = (value: boolean) => t(value ? "on" : "off");
  const entries = [
    [t("frequency"), `${formatFrequency(settings.frequency)} Hz`],
    [t("demodulation"), t(settings.mode as Mode)],
    [t("bandwidth"), `${settings.bandwidth} Hz`],
    [t("ppmCorrection"), `${value.source.ppm} ppm`],
    [t("tunerAgc"), enabled(value.source.gainDb === null)],
    [
      t("gain"),
      value.source.gainDb === null
        ? t("automatic")
        : `${value.source.gainDb} dB`,
    ],
    [t("deemphasis"), settings.emphasis ? `${settings.emphasis} µs` : t("off")],
    [t("squelchMode"), t(settings.squelchMode)],
    [t("squelch"), `${settings.squelch} dB`],
    [t("noiseReduction"), enabled(settings.noiseReduction)],
    [t("highPass"), settings.highPass ? `${settings.highPass} Hz` : t("off")],
    [t("lowPass"), settings.lowPass ? `${settings.lowPass} Hz` : t("off")],
    [t("audioMode"), t(audioModeLabels[settings.audioMode])],
    [
      t("decimation"),
      settings.decimation ? `1/${settings.decimation}` : t("automatic"),
    ],
    [t("iqCorrection"), enabled(settings.iqCorrection)],
    [t("invertIq"), enabled(settings.invertIq)],
  ];
  return (
    <section
      aria-label={t("recordingSettings")}
      className="border-t border-slate-100 pt-5 text-sm"
    >
      <dl className="grid gap-4 sm:grid-cols-2">
        {entries.map(([label, text]) => (
          <div key={label}>
            <dt className="text-slate-500">{label}</dt>
            <dd className="mt-2 text-slate-700">{text}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}
