import { useI18n } from "@/lib/i18n/provider";
import type { Encoding } from "@/lib/recording-types";
import { RecordingFormat } from "@/lib/recording-types";
import { NumberField, SelectField } from "../ui/fields";
export function EncodingFields({
  value,
  onChange,
  disabled,
}: {
  value: Encoding;
  onChange(value: Encoding): void;
  disabled?: boolean;
}) {
  const { t } = useI18n();
  const patch = (change: Partial<Encoding>) =>
    onChange({ ...value, ...change });
  return (
    <div className="grid gap-5 sm:grid-cols-2">
      <SelectField
        required
        label={t("format")}
        value={value.format}
        disabled={disabled}
        options={Object.values(RecordingFormat).map((value) => ({
          value,
          label: value === RecordingFormat.Iq ? t("iqRaw") : value,
        }))}
        onChange={(format) => patch({ format: format as Encoding["format"] })}
      />
      {value.format === RecordingFormat.Iq && (
        <p className="text-sm leading-relaxed text-slate-400 sm:self-center">
          {t("iqRecordingHint")}
        </p>
      )}
      {value.format === RecordingFormat.Flac && (
        <NumberField
          required
          label={t("compression")}
          value={value.compression}
          min={0}
          max={8}
          disabled={disabled}
          onChange={(compression) => patch({ compression })}
        />
      )}
      {value.format === RecordingFormat.Mp3 && (
        <>
          <SelectField
            required
            label={t("bitrateMode")}
            value={value.bitrateMode}
            disabled={disabled}
            options={["cbr", "abr", "vbr"].map((value) => ({
              value,
              label: value.toUpperCase(),
            }))}
            onChange={(bitrateMode) =>
              patch({ bitrateMode: bitrateMode as Encoding["bitrateMode"] })
            }
          />
          {value.bitrateMode === "vbr" ? (
            <div>
              <NumberField
                required
                label={t("quality")}
                value={value.quality}
                min={0}
                max={9}
                disabled={disabled}
                onChange={(quality) => patch({ quality })}
              />
              <p className="mt-2 text-sm text-slate-400">
                {t("encodingQualityHint")}
              </p>
            </div>
          ) : (
            <SelectField
              required
              label={t("bitrate")}
              value={value.bitrate}
              disabled={disabled}
              options={[64, 96, 128, 160, 192, 256, 320].map((value) => ({
                value,
                label: `${value} kbps`,
              }))}
              onChange={(bitrate) => patch({ bitrate: +bitrate })}
            />
          )}
        </>
      )}
    </div>
  );
}
