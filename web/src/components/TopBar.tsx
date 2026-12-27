import { Endpoint, Overview } from "../types";
import { BrandLogo } from "./BrandLogo";
import { StatusBadge } from "./StatusBadge";

interface TopBarProps {
  endpoints: Endpoint[];
  selectedEp: string;
  overview: Overview | null;
  busy: boolean;
  navOpen: boolean;
  onToggleNav: () => void;
  onSelectEndpoint: (epId: string) => void;
  onRefresh: () => void;
  onOpenAcademy: () => void;
}

export function TopBar({
  endpoints,
  selectedEp,
  overview,
  busy,
  navOpen,
  onToggleNav,
  onSelectEndpoint,
  onRefresh,
  onOpenAcademy
}: TopBarProps) {
  const auditLabel = overview
    ? overview.audit_chain_verified
      ? `OK (#${overview.audit_chain_seq ?? 0})`
      : "BROKEN"
    : "...";

  return (
    <header className="topbar">
      <div className="topbar-left">
        <button
          type="button"
          className="menu-toggle"
          aria-label={navOpen ? "Close navigation menu" : "Open navigation menu"}
          aria-expanded={navOpen}
          onClick={onToggleNav}
        >
          {navOpen ? "✕" : "☰"}
        </button>
        <BrandLogo size={38} />
        <span className="topbar-divider" aria-hidden="true" />
        <span className="muted topbar-subtitle" style={{ fontSize: 12 }}>
          Runtime Control Plane
        </span>
      </div>

      <div className="topbar-controls">
        <label className="mono muted" htmlFor="ep-select" style={{ fontSize: 12 }}>
          Endpoint:
        </label>
        <select
          id="ep-select"
          value={selectedEp}
          onChange={(e) => onSelectEndpoint(e.target.value)}
        >
          {endpoints.length === 0 ? (
            <option value="">No endpoints registered</option>
          ) : (
            endpoints.map((ep) => (
              <option key={ep.endpoint_id} value={ep.endpoint_id}>
                {ep.endpoint_id} ({ep.method} {ep.path_template})
              </option>
            ))
          )}
        </select>

        {overview && (
          <span title="Cryptographic Audit Hash Chain">
            <StatusBadge
              status={overview.audit_chain_verified ? `AUDIT ${auditLabel}` : "BROKEN"}
            />
          </span>
        )}

        <button type="button" onClick={onOpenAcademy}>
          Guided Academy
        </button>

        <button type="button" disabled={busy} onClick={onRefresh}>
          Refresh
        </button>
      </div>
    </header>
  );
}
