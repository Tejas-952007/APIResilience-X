import { NavId, Overview } from "../types";

interface NavRailProps {
  activeNav: NavId;
  open: boolean;
  overview: Overview | null;
  onSelect: (id: NavId) => void;
}

interface NavItemConfig {
  id: NavId;
  label: string;
  hint: string;
  section: "1. Monitor" | "2. Analyze" | "3. Recover" | "Learn";
  count?: (ov: Overview | null) => string | undefined;
  iconPath: string;
}

const NAV_ITEMS: NavItemConfig[] = [
  {
    id: "overview",
    label: "Overview",
    hint: "System health & KPIs",
    section: "1. Monitor",
    iconPath: "M3 13h8V3H3v10zm0 8h8v-6H3v6zm10 0h8V11h-8v10zm0-18v6h8V3h-8z"
  },
  {
    id: "observability",
    label: "Live Observation",
    hint: "Register & probe APIs",
    section: "1. Monitor",
    count: (ov) => (ov ? String(ov.endpoints_count) : undefined),
    iconPath: "M12 4.5C7 4.5 2.73 7.61 1 12c1.73 4.39 6 7.5 11 7.5s9.27-3.11 11-7.5c-1.73-4.39-6-7.5-11-7.5zM12 17c-2.76 0-5-2.24-5-5s2.24-5 5-5 5 2.24 5 5-2.24 5-5 5z"
  },
  {
    id: "drift",
    label: "Drift Detection",
    hint: "Baselines & breaking diffs",
    section: "2. Analyze",
    iconPath: "M3.5 18.49l6-6.01 4 4L22 6.92l-1.41-1.41-7.09 7.97-4-4L2 16.99z"
  },
  {
    id: "topology",
    label: "Dependency Map",
    hint: "Visual service graph",
    section: "2. Analyze",
    count: (ov) => (ov ? `${ov.dependency_nodes_count}/${ov.dependency_edges_count}` : undefined),
    iconPath: "M17 16l-4-4V8.82C14.16 8.4 15 7.3 15 6c0-1.66-1.34-3-3-3S9 4.34 9 6c0 1.3.84 2.4 2 2.82V12l-4 4H3v5h5v-3.05l4-4.2 4 4.2V21h5v-5h-4z"
  },
  {
    id: "impact",
    label: "Blast Radius",
    hint: "Affected workflows",
    section: "2. Analyze",
    count: (ov) => (ov ? String(ov.impact_runs_count) : undefined),
    iconPath: "M12 2L1 21h22L12 2zm1 14h-2v-2h2v2zm0-4h-2V8h2v4z"
  },
  {
    id: "adapters",
    label: "Adapter Recovery",
    hint: "6-step safe fix wizard",
    section: "3. Recover",
    count: (ov) => (ov ? `${ov.active_adapters_count}/${ov.adapters_count}` : undefined),
    iconPath: "M12 1L3 5v6c0 5.55 3.84 10.74 9 12 5.16-1.26 9-6.45 9-12V5l-9-4zm-2 16l-4-4 1.41-1.41L10 14.17l6.59-6.59L18 9l-8 8z"
  },
  {
    id: "simulator",
    label: "API Simulators",
    hint: "Inject test drift",
    section: "3. Recover",
    iconPath: "M8 5v14l11-7z"
  },
  {
    id: "audit",
    label: "Audit & Outbox",
    hint: "Tamper-evident logs",
    section: "3. Recover",
    count: (ov) => (ov?.audit_chain_seq != null ? `#${ov.audit_chain_seq}` : undefined),
    iconPath: "M14 2H6c-1.1 0-1.99.9-1.99 2L4 20c0 1.1.89 2 1.99 2H18c1.1 0 2-.9 2-2V8l-6-6zm2 16H8v-2h8v2zm0-4H8v-2h8v2zm-3-5V3.5L18.5 9H13z"
  },
  {
    id: "docs",
    label: "Docs & Guide",
    hint: "Beginner manual & API",
    section: "Learn",
    iconPath: "M18 2H6c-1.1 0-2 .9-2 2v16c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zM6 4h5v8l-2.5-1.5L6 12V4z"
  }
];

export function NavRail({ activeNav, open, overview, onSelect }: NavRailProps) {
  const sections: Array<NavItemConfig["section"]> = [
    "1. Monitor",
    "2. Analyze",
    "3. Recover",
    "Learn"
  ];

  return (
    <aside className={`nav-rail ${open ? "open" : ""}`} aria-label="Primary navigation">
      {sections.map((section, sIdx) => (
        <div
          key={section}
          className={`nav-group ${sIdx > 0 ? "nav-group-divided" : ""}`}
        >
          <div className="nav-section-label">{section}</div>
          {NAV_ITEMS.filter((item) => item.section === section).map((item) => {
            const count = item.count?.(overview);
            const isActive = activeNav === item.id;
            return (
              <button
                key={item.id}
                type="button"
                className={`nav-item ${isActive ? "active" : ""}`}
                aria-current={isActive ? "page" : undefined}
                onClick={() => onSelect(item.id)}
              >
                <span className="nav-item-main">
                  <svg
                    width="16"
                    height="16"
                    viewBox="0 0 24 24"
                    fill="currentColor"
                    aria-hidden="true"
                    className="nav-icon"
                  >
                    <path d={item.iconPath} />
                  </svg>
                  <span className="nav-text">
                    <span className="nav-label">{item.label}</span>
                    <span className="nav-hint">{item.hint}</span>
                  </span>
                </span>
                {count !== undefined && <span className="nav-count">{count}</span>}
              </button>
            );
          })}
        </div>
      ))}
    </aside>
  );
}
