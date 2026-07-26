import type { ReactNode } from "react";

export type BadgeVariant = "default" | "ok" | "off" | "warn" | "danger" | "accent";

export type BadgeProps = {
  children: ReactNode;
  variant?: BadgeVariant;
  className?: string;
};

const VARIANT_CLASS: Record<BadgeVariant, string> = {
  default: "",
  ok: "ok",
  off: "off",
  warn: "warn",
  danger: "danger",
  accent: "accent",
};

export function Badge({ children, variant = "default", className = "" }: BadgeProps) {
  const v = VARIANT_CLASS[variant];
  const classes = ["badge", v, className].filter(Boolean).join(" ");
  return <span className={classes}>{children}</span>;
}
