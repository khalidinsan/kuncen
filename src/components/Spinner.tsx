type Props = {
  size?: number;
  className?: string;
  label?: string;
};

/** Lightweight CSS spinner for buttons & inline busy states. */
export function Spinner({ size = 14, className = "", label }: Props) {
  return (
    <span
      className={`spinner ${className}`.trim()}
      style={{ width: size, height: size }}
      role="status"
      aria-label={label ?? "Loading"}
    />
  );
}
