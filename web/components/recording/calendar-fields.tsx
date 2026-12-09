import { useI18n } from "@/lib/i18n/provider";
import type { CalendarSpec } from "@/lib/recording-types";
import { NumberField, SelectField, Toggle } from "../ui/fields";
import { FieldLabel } from "../ui/field-label";
const days = ["mo", "tu", "we", "th", "fr", "sa", "su"] as const;
export const textInput =
  "mt-2 block w-full min-w-0 rounded-md border border-slate-200 bg-white px-3 py-2.5 text-sm font-normal text-slate-700 outline-none disabled:opacity-50";
export function CalendarFields({
  value,
  onChange,
  timezone,
  disabled,
}: {
  value: CalendarSpec;
  onChange(value: CalendarSpec): void;
  timezone: string;
  disabled?: boolean;
}) {
  const { t } = useI18n();
  const patch = (change: Partial<CalendarSpec>) =>
    onChange({ ...value, ...change });
  const monthly = value.frequency === "monthly" || value.frequency === "yearly";
  return (
    <div className="space-y-5">
      <p className="text-sm text-slate-400">
        {t("serverTimezone", { timezone })}
      </p>
      <div className="grid gap-5 sm:grid-cols-2">
        <label className="text-sm text-slate-500">
          <FieldLabel label={t("startsAt")} required />
          <input
            aria-label={t("startsAt")}
            className={textInput}
            type="datetime-local"
            required
            disabled={disabled}
            value={value.start.slice(0, 16)}
            onChange={(e) =>
              patch({ start: e.target.value ? e.target.value + ":00" : "" })
            }
          />
        </label>
        <NumberField
          required
          label={t("durationMinutes")}
          value={value.durationMinutes}
          min={1}
          max={525600}
          unit={t("minutes")}
          disabled={disabled}
          onChange={(durationMinutes) => patch({ durationMinutes })}
        />
        <SelectField
          required
          label={t("repeats")}
          value={value.frequency}
          disabled={disabled}
          options={(
            ["once", "daily", "weekly", "monthly", "yearly"] as const
          ).map((frequency) => ({ value: frequency, label: t(frequency) }))}
          onChange={(frequency) =>
            patch({
              frequency: frequency as CalendarSpec["frequency"],
              monthDay: null,
              nth: null,
              weekdays: [],
            })
          }
        />
        {value.frequency !== "once" && (
          <NumberField
            required
            label={t("interval")}
            value={value.interval}
            min={1}
            max={999}
            disabled={disabled}
            onChange={(interval) => patch({ interval })}
          />
        )}
        {monthly && (
          <SelectField
            required
            label={t("monthlyPattern")}
            value={value.nth === null ? "date" : "weekday"}
            disabled={disabled}
            options={[
              { value: "date", label: t("datePattern") },
              { value: "weekday", label: t("weekdayPattern") },
            ]}
            onChange={(kind) =>
              patch(
                kind === "date"
                  ? {
                      monthDay: +value.start.slice(8, 10),
                      nth: null,
                      weekdays: [],
                    }
                  : { monthDay: null, nth: 1, weekdays: ["mo"] },
              )
            }
          />
        )}
        {monthly && value.nth === null && (
          <NumberField
            required
            label={t("monthDay")}
            value={value.monthDay ?? +value.start.slice(8, 10)}
            min={1}
            max={31}
            disabled={disabled}
            onChange={(monthDay) => patch({ monthDay })}
          />
        )}
        {monthly && value.nth !== null && (
          <>
            <SelectField
              required
              label={t("nthWeekday")}
              value={value.nth}
              disabled={disabled}
              options={(
                ["first", "second", "third", "fourth", "fifth", "last"] as const
              ).map((key, i) => ({
                value: i === 5 ? -1 : i + 1,
                label: t(key),
              }))}
              onChange={(nth) => patch({ nth: +nth })}
            />
            <SelectField
              required
              label={t("weekdays")}
              value={value.weekdays[0] ?? "mo"}
              disabled={disabled}
              options={days.map((day) => ({ value: day, label: t(day) }))}
              onChange={(day) => patch({ weekdays: [day] })}
            />
          </>
        )}
      </div>
      {value.frequency === "weekly" && (
        <div className="grid grid-cols-4 gap-3 sm:grid-cols-7">
          {days.map((day) => (
            <Toggle
              key={day}
              label={t(day)}
              checked={value.weekdays.includes(day)}
              disabled={disabled}
              onChange={(checked) =>
                patch({
                  weekdays: checked
                    ? [...value.weekdays, day]
                    : value.weekdays.filter((v) => v !== day),
                })
              }
            />
          ))}
        </div>
      )}
      {value.frequency !== "once" && (
        <div className="space-y-4">
          <Toggle
            label={t("noEnd")}
            checked={value.until === null}
            disabled={disabled}
            onChange={(noEnd) =>
              patch({
                until: noEnd ? null : value.start.slice(0, 10) + "T23:59:59",
              })
            }
          />
          {value.until !== null && (
            <label className="block text-sm text-slate-500">
              <FieldLabel label={t("until")} required />
              <input
                aria-label={t("until")}
                className={textInput}
                type="date"
                required
                disabled={disabled}
                value={value.until.slice(0, 10)}
                onChange={(e) =>
                  patch({
                    until: e.target.value ? e.target.value + "T23:59:59" : "",
                  })
                }
              />
            </label>
          )}
        </div>
      )}
    </div>
  );
}
