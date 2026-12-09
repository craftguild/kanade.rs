"use client";
import { useEffect, useRef } from "react";
import { X } from "lucide-react";
import { useI18n } from "@/lib/i18n/provider";
import type { RadioModel } from "@/lib/use-radio";
import SourceControls from "./source-controls";
import { IconButton } from "./ui/buttons";

export default function SourceDialog({
  radio,
  locked = false,
  onClose,
}: {
  radio: RadioModel;
  locked?: boolean;
  onClose(): void;
}) {
  const { t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const element = dialog.current!;
    const opener = document.activeElement as HTMLElement | null;
    element.showModal();
    return () => {
      element.close();
      opener?.focus();
    };
  }, []);
  return (
    <dialog
      ref={dialog}
      aria-label={t("settings")}
      data-testid="source-settings"
      className="fixed inset-0 m-auto max-h-[calc(100dvh_-_2rem)] w-[calc(100%_-_2rem)] max-w-md overflow-hidden rounded-md border-0 outline-none bg-white p-0 text-slate-700 shadow-xl backdrop:bg-black/50"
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
          <h2 className="font-semibold">{t("settings")}</h2>
          <IconButton aria-label={t("closeSourceSettings")} onClick={onClose}>
            <X size={17} />
          </IconButton>
        </header>
        <div className="min-h-0 overflow-y-auto overscroll-contain p-5">
          <SourceControls radio={radio} locked={locked} />
        </div>
        <footer className="shrink-0 border-t border-slate-100 bg-gray-50 p-5 text-sm leading-relaxed text-slate-400">
          {t("unknownCapability")}
        </footer>
      </div>
    </dialog>
  );
}
