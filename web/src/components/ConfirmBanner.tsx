import { PendingConfirm } from "../types";

interface ConfirmBannerProps {
  pendingConfirm: PendingConfirm | null;
  actor: string;
  busy: boolean;
  onConfirm: (action: PendingConfirm) => void;
  onCancel: () => void;
}

export function ConfirmBanner({
  pendingConfirm,
  actor,
  busy,
  onConfirm,
  onCancel
}: ConfirmBannerProps) {
  if (!pendingConfirm) return null;

  return (
    <div
      role="alertdialog"
      aria-label={`Confirm ${pendingConfirm.title}`}
      className={`banner ${pendingConfirm.danger ? "err" : ""}`}
      style={{ marginBottom: 14 }}
    >
      <div style={{ fontWeight: 700, marginBottom: 4 }}>
        Confirm {pendingConfirm.title}: {pendingConfirm.target} (actor: {actor || "<empty>"})
      </div>
      <div style={{ marginBottom: 8 }}>{pendingConfirm.consequence}</div>
      <div className="row">
        <button
          className={pendingConfirm.danger ? "danger" : "primary"}
          disabled={busy}
          onClick={() => onConfirm(pendingConfirm)}
        >
          Confirm {pendingConfirm.title}
        </button>
        <button disabled={busy} onClick={onCancel}>
          Cancel
        </button>
      </div>
    </div>
  );
}
