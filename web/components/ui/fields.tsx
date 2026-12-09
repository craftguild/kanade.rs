"use client";
import { useId, useRef, useState } from "react";
import { useI18n } from "@/lib/i18n/provider";
import { FieldLabel } from "./field-label";

export { Select, SelectField, type Option } from "./select";

export function NumberField({
  label,
  value,
  onChange,
  min,
  max,
  step = 1,
  disabled = false,
  unit,
  required = false,
}: {
  label: string;
  value: number;
  onChange(value: number): void;
  min?: number;
  max?: number;
  step?: number;
  disabled?: boolean;
  unit?: string;
  required?: boolean;
}) {
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  const { t } = useI18n();
  function advance(direction: number) {
    if (!input.current || disabled) return;
    input.current.stepUp(direction);
    const next = input.current.valueAsNumber;
    if (Number.isFinite(next) && next !== value) onChange(next);
  }
  return (
    <div className="block text-sm font-normal text-slate-500">
      <label htmlFor={id}>
        <FieldLabel label={label} required={required} />
      </label>
      <div className="mt-2 flex items-center gap-2">
        <div
          className={
            "relative min-w-0 flex-1 " + (disabled ? "opacity-50" : "")
          }
        >
          <input
            ref={input}
            id={id}
            aria-label={label}
            type="number"
            required={required}
            className="block w-full min-w-0 appearance-none rounded-md border border-slate-200 bg-white py-2.5 pl-3 pr-10 text-sm text-slate-700 outline-none disabled:cursor-default [appearance:textfield] [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none"
            key={value}
            defaultValue={value}
            min={min}
            max={max}
            step={step}
            disabled={disabled}
            onKeyDown={(event) => {
              if (event.key === "Enter") event.currentTarget.blur();
            }}
            onBlur={(event) => {
              const next = event.currentTarget.valueAsNumber;
              if (required && !Number.isFinite(next)) return;
              if (next !== value) onChange(next);
            }}
          />
          <div className="absolute inset-y-px right-px flex w-7 flex-col overflow-hidden rounded-r-md border-l border-slate-200">
            {[1, -1].map((direction) => (
              <button
                key={direction}
                type="button"
                aria-label={t(
                  direction > 0 ? "increaseField" : "decreaseField",
                  { label },
                )}
                disabled={disabled}
                className="flex flex-1 items-center justify-center text-slate-400 outline-none enabled:hover:bg-violet-50 enabled:hover:text-violet-600 disabled:cursor-default [&+button]:border-t [&+button]:border-slate-200"
                onPointerDown={(event) => event.preventDefault()}
                onClick={() => advance(direction)}
              >
                <span
                  aria-hidden="true"
                  className={
                    "h-0 w-0 border-x-[3px] border-x-transparent " +
                    (direction > 0
                      ? "border-b-[4px] border-b-current"
                      : "border-t-[4px] border-t-current")
                  }
                />
              </button>
            ))}
          </div>
        </div>
        {unit && <span className="text-sm text-slate-400">{unit}</span>}
      </div>
    </div>
  );
}
export function Toggle({
  label,
  checked,
  onChange,
  disabled = false,
  hint,
}: {
  label: string;
  checked: boolean;
  onChange?(checked: boolean): void;
  disabled?: boolean;
  hint?: string;
}) {
  return (
    <label
      className={
        "flex items-center justify-between gap-3 text-sm " +
        (disabled ? "text-slate-400" : "text-slate-600")
      }
      title={hint}
    >
      <span>{label}</span>
      <span className="relative inline-flex size-4 shrink-0">
        <input
          type="checkbox"
          className="peer size-4 appearance-none rounded-[3px] border border-slate-300 bg-white checked:border-violet-600 checked:bg-violet-600 outline-none disabled:cursor-default disabled:opacity-50"
          aria-label={label}
          checked={checked}
          disabled={disabled}
          onChange={(event) => onChange?.(event.target.checked)}
        />
        <span
          aria-hidden="true"
          className="pointer-events-none absolute left-[5px] top-[2px] h-[9px] w-[5px] rotate-45 border-r-2 border-b-2 border-white opacity-0 peer-checked:opacity-100 peer-disabled:opacity-50"
        />
      </span>
    </label>
  );
}
export function Slider({
  label,
  value,
  min,
  max,
  step,
  disabled = false,
  onChange,
  suffix = "",
  scale = 1,
  live = false,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  disabled?: boolean;
  onChange(value: number): void;
  suffix?: string;
  scale?: number;
  live?: boolean;
}) {
  const [display, setDisplay] = useState(value);
  const [previous, setPrevious] = useState(value);
  if (previous !== value) {
    setPrevious(value);
    setDisplay(value);
  }
  return (
    <label className="block text-sm font-normal text-slate-500">
      <span className="flex justify-between gap-2">
        <span>{label}</span>
        <span>
          {Math.round(display * scale * 100) / 100}
          {suffix}
        </span>
      </span>
      <input
        aria-label={label}
        type="range"
        className="mt-3 h-1 w-full outline-none cursor-pointer accent-violet-600 disabled:cursor-default disabled:opacity-50"
        value={display}
        min={min}
        max={max}
        step={step}
        disabled={disabled}
        onChange={(event) => {
          setDisplay(+event.target.value);
          if (live) onChange(+event.target.value);
        }}
        onPointerUp={(event) => onChange(+event.currentTarget.value)}
        onKeyUp={(event) => onChange(+event.currentTarget.value)}
      />
    </label>
  );
}
