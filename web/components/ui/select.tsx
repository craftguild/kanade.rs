"use client";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { Check, ChevronDown } from "lucide-react";
import { FieldLabel } from "./field-label";

export interface Option {
  value: string | number;
  label: string;
  disabled?: boolean;
}
export function Select({
  label,
  value,
  options,
  onChange,
  disabled = false,
  compact = false,
  required = false,
}: {
  label: string;
  value: string | number;
  options: Option[];
  onChange(value: string): void;
  disabled?: boolean;
  compact?: boolean;
  required?: boolean;
}) {
  const id = useId(),
    container = useRef<HTMLDivElement>(null),
    trigger = useRef<HTMLButtonElement>(null),
    list = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false),
    [active, setActive] = useState(0);
  const selected = options.findIndex(
    (option) => String(option.value) === String(value),
  );
  useLayoutEffect(() => {
    if (!open) return;
    const button = trigger.current!,
      popup = list.current!;
    // The top layer escapes dialog and scrolling-container clipping while
    // retaining DOM ancestry for focus, outside clicks and inherited styles.
    popup.showPopover();
    function position() {
      const box = button.getBoundingClientRect();
      const gutter = 8,
        gap = 4,
        maximumHeight = 256;
      const viewportWidth = document.documentElement.clientWidth;
      const below = Math.max(0, window.innerHeight - box.bottom - gap - gutter);
      const above = Math.max(0, box.top - gap - gutter);
      const down =
        below >= Math.min(maximumHeight, popup.scrollHeight) || below >= above;
      popup.style.minWidth = `${Math.min(box.width, viewportWidth - gutter * 2)}px`;
      popup.style.maxWidth = `${viewportWidth - gutter * 2}px`;
      popup.style.maxHeight = `${Math.min(maximumHeight, down ? below : above)}px`;
      const size = popup.getBoundingClientRect();
      popup.style.left = `${Math.max(gutter, Math.min(box.left, viewportWidth - size.width - gutter))}px`;
      popup.style.top = `${down ? box.bottom + gap : box.top - gap - size.height}px`;
    }
    position();
    const observer = new ResizeObserver(position);
    observer.observe(button);
    observer.observe(popup);
    window.addEventListener("resize", position);
    document.addEventListener("scroll", position, true);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", position);
      document.removeEventListener("scroll", position, true);
      popup.hidePopover();
    };
  }, [open]);
  useEffect(() => {
    if (!open) return;
    const close = (event: PointerEvent) => {
      if (!container.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", close);
    return () => document.removeEventListener("pointerdown", close);
  }, [open]);
  function move(direction: number) {
    for (let i = 1; i <= options.length; i++) {
      const next = (active + direction * i + options.length) % options.length;
      if (!options[next].disabled) {
        setActive(next);
        break;
      }
    }
  }
  function choose(index: number) {
    if (options[index] && !options[index].disabled) {
      onChange(String(options[index].value));
      setOpen(false);
    }
  }
  return (
    <div ref={container} className="relative min-w-0">
      <button
        ref={trigger}
        type="button"
        role="combobox"
        aria-label={label}
        aria-required={required || undefined}
        aria-expanded={open}
        aria-controls={id}
        aria-haspopup="listbox"
        aria-activedescendant={open ? id + "-" + active : undefined}
        disabled={disabled}
        className={
          "w-full min-w-0 rounded-md border border-slate-200 bg-white text-sm text-slate-700 outline-none hover:border-violet-300 disabled:cursor-default disabled:opacity-50 " +
          (compact ? "px-2.5 py-2" : "mt-2 px-3 py-2.5") +
          " flex items-center justify-between gap-2 text-left"
        }
        onClick={() => {
          setActive(Math.max(0, selected));
          setOpen(!open);
        }}
        onBlur={(event) => {
          if (
            !event.currentTarget.parentElement?.contains(
              event.relatedTarget as Node,
            )
          )
            setOpen(false);
        }}
        onKeyDown={(event) => {
          if (
            [
              "ArrowDown",
              "ArrowUp",
              "Enter",
              " ",
              "Escape",
              "Home",
              "End",
            ].includes(event.key)
          )
            event.preventDefault();
          if (event.key === "Escape" || event.key === "Tab") {
            setOpen(false);
            return;
          }
          if (
            !open &&
            ["ArrowDown", "ArrowUp", "Enter", " "].includes(event.key)
          ) {
            setActive(Math.max(0, selected));
            setOpen(true);
            return;
          }
          if (event.key === "ArrowDown") move(1);
          if (event.key === "ArrowUp") move(-1);
          if (event.key === "Home")
            setActive(options.findIndex((option) => !option.disabled));
          if (event.key === "End")
            setActive(
              options.length -
                1 -
                options
                  .slice()
                  .reverse()
                  .findIndex((option) => !option.disabled),
            );
          if (open && (event.key === "Enter" || event.key === " "))
            choose(active);
        }}
      >
        <span className="truncate">
          {options[selected]?.label ?? String(value)}
        </span>
        <ChevronDown
          size={14}
          className={
            "shrink-0 text-slate-400 transition-transform duration-150 motion-reduce:transition-none " +
            (open ? "rotate-180" : "rotate-0")
          }
          aria-hidden="true"
        />
      </button>
      {open && (
        <div
          ref={list}
          id={id}
          role="listbox"
          aria-label={label}
          popover="manual"
          className="fixed inset-auto m-0 w-max overflow-auto rounded-lg border border-slate-200 bg-white p-1 shadow-lg"
        >
          {options.map((option, index) => (
            <div
              role="option"
              id={id + "-" + index}
              aria-selected={index === selected}
              aria-disabled={!!option.disabled}
              key={option.value}
              className={
                "flex cursor-pointer items-center justify-between gap-3 whitespace-nowrap rounded-md px-3 py-2 text-sm " +
                (option.disabled
                  ? "cursor-default text-slate-300"
                  : index === active
                    ? "bg-violet-50 text-violet-700"
                    : "text-slate-700 hover:bg-violet-50")
              }
              onMouseEnter={() => setActive(index)}
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => choose(index)}
            >
              {option.label}
              {index === selected && <Check size={13} aria-hidden="true" />}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
export function SelectField(props: Parameters<typeof Select>[0]) {
  return (
    <div className="block text-sm font-normal text-slate-500">
      <FieldLabel label={props.label} required={props.required} />
      <Select {...props} />
    </div>
  );
}
