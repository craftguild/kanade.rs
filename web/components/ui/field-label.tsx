import { useI18n } from "@/lib/i18n/provider";

export function FieldLabel({
  label,
  required = false,
}: {
  label: string;
  required?: boolean;
}) {
  const { t } = useI18n();
  return (
    <span className="inline-flex items-center gap-2">
      <span>{label}</span>
      {required && (
        <span
          aria-hidden="true"
          className="rounded bg-red-50 px-1 py-0.5 text-sm font-normal leading-none text-red-600"
        >
          {t("required")}
        </span>
      )}
    </span>
  );
}
