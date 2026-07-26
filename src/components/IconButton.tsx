import type { ButtonHTMLAttributes, ReactNode } from "react";

export type IconButtonProps = Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  "children"
> & {
  icon: ReactNode;
  /** Accessible name (required for icon-only buttons). */
  label: string;
  size?: "sm" | "md" | "lg";
  variant?: "default" | "danger";
};

export function IconButton({
  icon,
  label,
  size = "md",
  variant = "default",
  className = "",
  type = "button",
  ...rest
}: IconButtonProps) {
  const sizeClass = size === "md" ? "" : size;
  const variantClass = variant === "danger" ? "danger" : "";
  const classes = ["icon-btn", sizeClass, variantClass, className]
    .filter(Boolean)
    .join(" ");

  return (
    <button
      type={type}
      className={classes}
      aria-label={label}
      title={rest.title ?? label}
      {...rest}
    >
      {icon}
    </button>
  );
}
