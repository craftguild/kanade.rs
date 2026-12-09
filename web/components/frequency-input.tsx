"use client";
import { useEffect, useRef, useState } from "react";
import { ChevronLeft, ChevronRight, Pencil } from "lucide-react";
import { useI18n } from "@/lib/i18n/provider";
import { formatFrequency, parseFrequency } from "@/lib/frequency";
import { MIN_FREQUENCY_HZ, MAX_FREQUENCY_HZ } from "@/lib/types";
import { IconButton } from "./ui/buttons";
const STEP_HZ = 100_000;

export default function FrequencyInput({
  frequency,
  disabled,
  onTune,
}: {
  frequency: number;
  disabled: boolean;
  onTune(hz: number): void;
}) {
  const { t } = useI18n();
  const [editing, setEditing] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const digits = useRef<HTMLDivElement>(null);
  const [truncated, setTruncated] = useState(false);
  const formatted = formatFrequency(frequency);
  useEffect(() => {
    if (editing) {
      input.current?.focus();
      input.current?.select();
    }
  }, [editing]);
  useEffect(() => {
    const element = digits.current;
    if (!element) return;
    const observer = new ResizeObserver(() =>
      setTruncated(element.scrollWidth > element.clientWidth),
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, [editing]);
  return (
    <div className="flex h-[38px] min-w-0 items-center gap-2 sm:gap-3">
      <div className="relative min-w-0 flex-1 text-2xl font-medium tabular-nums text-[#262039]">
        {editing ? (
          <input
            ref={input}
            aria-label={t("frequency")}
            className="w-full min-w-0 max-w-[15ch] bg-transparent outline-none disabled:opacity-50"
            inputMode="numeric"
            defaultValue={formatted}
            disabled={disabled}
            onBlur={(event) => {
              setEditing(false);
              const next = parseFrequency(event.currentTarget.value);
              if (next !== frequency) onTune(next);
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") event.currentTarget.value = formatted;
              if (event.key === "Enter" || event.key === "Escape")
                event.currentTarget.blur();
            }}
          />
        ) : (
          <div
            ref={digits}
            className={
              "flex h-8 select-none items-center overflow-hidden leading-none " +
              (truncated ? "opacity-0" : "")
            }
            role="group"
            aria-label={t("frequency")}
            title={`${formatted} Hz`}
          >
            {formatted.split("").map((digit, index) => {
              if (digit === ".")
                return (
                  <span
                    key={index}
                    aria-hidden="true"
                    className="inline-flex h-8 items-center align-top leading-none"
                  >
                    .
                  </span>
                );
              const place = 10 ** (11 - index + Math.floor(index / 4));
              const up = frequency + place <= MAX_FREQUENCY_HZ;
              const down = frequency - place >= MIN_FREQUENCY_HZ;
              const blocked = disabled || (!up && !down);
              const change = (increase: boolean) => {
                if (!disabled && (increase ? up : down))
                  onTune(frequency + (increase ? place : -place));
              };
              return (
                <div
                  key={index}
                  role="spinbutton"
                  aria-label={t("frequencyDigit", { step: place })}
                  aria-valuemin={MIN_FREQUENCY_HZ}
                  aria-valuemax={MAX_FREQUENCY_HZ}
                  aria-valuenow={frequency}
                  aria-valuetext={`${formatted} Hz`}
                  aria-disabled={blocked}
                  title={t("frequencyDigitHint")}
                  tabIndex={blocked ? -1 : 0}
                  className="relative inline-flex h-8 items-center rounded-sm align-top leading-none outline-none aria-disabled:opacity-40"
                  onClick={(event) => {
                    const box = event.currentTarget.getBoundingClientRect();
                    change(event.clientY < box.top + box.height / 2);
                  }}
                  onKeyDown={(event) => {
                    if (event.key === "ArrowUp" || event.key === "ArrowDown") {
                      event.preventDefault();
                      change(event.key === "ArrowUp");
                    }
                  }}
                >
                  <span
                    aria-hidden="true"
                    className="pointer-events-none relative z-10"
                  >
                    {digit}
                  </span>
                  <span
                    aria-hidden="true"
                    className={
                      "absolute inset-x-0 top-0 h-1/2 rounded-t-sm " +
                      (!disabled && up
                        ? "cursor-pointer hover:bg-violet-100"
                        : "cursor-default")
                    }
                  />
                  <span
                    aria-hidden="true"
                    className={
                      "absolute inset-x-0 bottom-0 h-1/2 rounded-b-sm " +
                      (!disabled && down
                        ? "cursor-pointer hover:bg-violet-100"
                        : "cursor-default")
                    }
                  />
                </div>
              );
            })}
          </div>
        )}
        {!editing && truncated && (
          <span
            data-testid="frequency-overflow"
            aria-hidden="true"
            className="pointer-events-none absolute inset-x-0 top-0 h-8 select-none truncate leading-8"
          >
            {formatted}
          </span>
        )}
      </div>
      <span className="shrink-0 text-sm text-slate-400">Hz</span>
      {!editing && (
        <IconButton
          className="max-sm:size-6"
          aria-label={t("editFrequency")}
          disabled={disabled}
          onClick={() => setEditing(true)}
        >
          <Pencil size={14} />
        </IconButton>
      )}
      <div className="flex shrink-0 items-center gap-1.5 sm:gap-2">
        <IconButton
          className="max-sm:w-6"
          aria-label={t("decreaseFrequency")}
          title={t("decreaseFrequencyHint")}
          disabled={
            disabled || editing || frequency - STEP_HZ < MIN_FREQUENCY_HZ
          }
          onClick={() => onTune(frequency - STEP_HZ)}
        >
          <ChevronLeft size={14} />
        </IconButton>
        <IconButton
          className="max-sm:w-6"
          aria-label={t("increaseFrequency")}
          title={t("increaseFrequencyHint")}
          disabled={
            disabled || editing || frequency + STEP_HZ > MAX_FREQUENCY_HZ
          }
          onClick={() => onTune(frequency + STEP_HZ)}
        >
          <ChevronRight size={14} />
        </IconButton>
      </div>
    </div>
  );
}
