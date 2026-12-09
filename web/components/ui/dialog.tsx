"use client";
import { useEffect, useRef, type ReactNode } from "react";
import { X } from "lucide-react";
import { useI18n } from "@/lib/i18n/provider";
import { IconButton } from "./buttons";
export function Dialog({
  title,
  children,
  footer,
  onClose,
  wide = false,
}: {
  title: string;
  children: ReactNode;
  footer?: ReactNode;
  onClose(): void;
  wide?: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null),
    { t } = useI18n();
  useEffect(() => {
    const element = ref.current!,
      opener = document.activeElement as HTMLElement | null;
    element.showModal();
    return () => {
      element.close();
      opener?.focus();
    };
  }, []);
  return (
    <dialog
      ref={ref}
      aria-label={title}
      className={`fixed inset-0 m-auto max-h-[calc(100dvh_-_2rem)] w-[calc(100%_-_2rem)] ${wide ? "max-w-2xl" : "max-w-md"} overflow-hidden rounded-md border-0 bg-white p-0 text-slate-700 shadow-xl outline-none backdrop:bg-black/50`}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onKeyDownCapture={(event) => {
        if (
          event.key === "Escape" &&
          !(event.target as Element).closest(
            '[role="combobox"][aria-expanded="true"]',
          )
        ) {
          event.preventDefault();
          event.stopPropagation();
          onClose();
        }
      }}
      onClick={(event) => {
        if (event.target !== event.currentTarget) return;
        const box = event.currentTarget.getBoundingClientRect();
        if (
          event.clientX < box.left ||
          event.clientX > box.right ||
          event.clientY < box.top ||
          event.clientY > box.bottom
        )
          onClose();
      }}
    >
      <div className="flex max-h-[calc(100dvh_-_2rem)] flex-col">
        <header className="flex shrink-0 items-center justify-between border-b border-slate-100 bg-gray-50 p-5">
          <h2 className="font-semibold">{title}</h2>
          <IconButton aria-label={t("closeDialog")} onClick={onClose}>
            <X size={17} />
          </IconButton>
        </header>
        <div
          data-testid="dialog-body"
          className="min-h-0 overflow-y-auto overscroll-contain p-5"
        >
          {children}
        </div>
        {footer && (
          <footer className="shrink-0 border-t border-slate-100 bg-gray-50 p-5 text-sm leading-relaxed text-slate-400">
            {footer}
          </footer>
        )}
      </div>
    </dialog>
  );
}
