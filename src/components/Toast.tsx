import { useEffect, useState } from "react";
import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import { IconButton } from "./IconButton";

export type ToastKind = "error" | "success" | "info";

type Props = {
  message: string | null;
  kind?: ToastKind;
  onClose: () => void;
  /** Auto-dismiss after ms. 0 = never. Default: success 4s, info 5s, error never. */
  duration?: number;
};

const ICONS = {
  error: AlertCircle,
  success: CheckCircle2,
  info: Info,
} as const;

const DEFAULT_DURATION: Record<ToastKind, number> = {
  success: 4000,
  info: 5000,
  error: 0,
};

export function Toast({
  message,
  kind = "error",
  onClose,
  duration,
}: Props) {
  const [visible, setVisible] = useState(false);
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    if (!message) {
      setVisible(false);
      setLeaving(false);
      return;
    }
    setLeaving(false);
    // next frame so enter animation runs
    const show = requestAnimationFrame(() => setVisible(true));
    const ms = duration ?? DEFAULT_DURATION[kind];
    let timer: number | undefined;
    if (ms > 0) {
      timer = window.setTimeout(() => dismiss(), ms);
    }
    return () => {
      cancelAnimationFrame(show);
      if (timer) window.clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [message, kind, duration]);

  function dismiss() {
    setLeaving(true);
    window.setTimeout(() => {
      setVisible(false);
      setLeaving(false);
      onClose();
    }, 160);
  }

  if (!message) return null;

  const Icon = ICONS[kind];
  const kindClass =
    kind === "error" ? "error" : kind === "success" ? "success" : "info";

  return (
    <div
      className={`toast toast-${kindClass} ${visible && !leaving ? "toast-in" : ""} ${leaving ? "toast-out" : ""}`}
      role="status"
    >
      <span className="toast-icon" aria-hidden>
        <Icon strokeWidth={2} />
      </span>
      <div className="toast-body">{message}</div>
      <div className="toast-actions">
        <IconButton
          label="Dismiss"
          onClick={dismiss}
          icon={<X strokeWidth={2} />}
          size="sm"
        />
      </div>
    </div>
  );
}
