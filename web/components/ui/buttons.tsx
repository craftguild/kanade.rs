import type { ComponentProps } from "react";

const buttonVariants = {
  primary: "bg-violet-600 text-white hover:bg-violet-700 ",
  secondary: "text-slate-500 hover:bg-slate-100 ",
  record: "bg-red-700 text-white enabled:hover:bg-red-800 ",
};

export function Button({
  variant = "secondary",
  className = "",
  ...props
}: ComponentProps<"button"> & { variant?: keyof typeof buttonVariants }) {
  return (
    <button
      {...props}
      className={
        "inline-flex items-center justify-center gap-2 rounded-md px-3 py-2 text-sm font-medium transition-colors outline-none disabled:cursor-default disabled:opacity-50 " +
        buttonVariants[variant] +
        className
      }
    />
  );
}
export function IconButton({
  className = "",
  ...props
}: ComponentProps<"button">) {
  return (
    <button
      type="button"
      {...props}
      className={
        "inline-flex size-8 shrink-0 items-center justify-center rounded-md text-slate-400 transition-colors outline-none hover:bg-violet-50 hover:text-violet-600 disabled:cursor-default disabled:opacity-50 " +
        className
      }
    />
  );
}
