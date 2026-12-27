import { useEffect, useState } from "react";
import { apiJson } from "./api";
import { GuidedAcademy } from "./components/GuidedAcademy";
import { NavRail } from "./components/NavRail";
import { TopBar } from "./components/TopBar";
import { Endpoint, NavId, Notice, Overview } from "./types";
import { AdaptersView } from "./views/AdaptersView";
import { AuditView } from "./views/AuditView";
import { DocsView } from "./views/DocsView";
import { DriftView } from "./views/DriftView";
import { ImpactView } from "./views/ImpactView";
import { ObservabilityView } from "./views/ObservabilityView";
import { OverviewView } from "./views/OverviewView";
import { SimulatorView } from "./views/SimulatorView";
import { TopologyView } from "./views/TopologyView";

export default function App() {
  const [activeNav, setActiveNav] = useState<NavId>("overview");
  const [navOpen, setNavOpen] = useState<boolean>(false);
  const [overview, setOverview] = useState<Overview | null>(null);
  const [endpoints, setEndpoints] = useState<Endpoint[]>([]);
  const [selectedEp, setSelectedEp] = useState<string>("");
  const [observations, setObservations] = useState<any[]>([]);
  const [diffReport, setDiffReport] = useState<any | null>(null);
  const [deps, setDeps] = useState<{ nodes: any[]; edges: any[] }>({ nodes: [], edges: [] });
  const [impactRuns, setImpactRuns] = useState<any[]>([]);
  const [adapters, setAdapters] = useState<any[]>([]);
  const [auditData, setAuditData] = useState<any | null>(null);
  const [actor, setActor] = useState<string>("tejas");
  const [simServices, setSimServices] = useState<any[]>([]);
  const [simSelections, setSimSelections] = useState<Record<string, string>>({});
  const [notice, setNotice] = useState<Notice>(null);
  const [busy, setBusy] = useState<boolean>(false);
  const [academySignal, setAcademySignal] = useState<number>(0);
  const [hasFingerprintSaved, setHasFingerprintSaved] = useState<boolean>(false);
  const [visitedAudit, setVisitedAudit] = useState<boolean>(false);

  async function refreshAll(epId?: string) {
    const targetEp = epId ?? selectedEp;
    try {
      const [ov, eps, dp, adp, aud, hist, sims] = await Promise.all([
        apiJson<Overview>("/api/overview"),
        apiJson<Endpoint[]>("/api/endpoints"),
        apiJson<{ nodes: any[]; edges: any[] }>("/api/dependencies"),
        apiJson<any[]>("/api/adapters"),
        apiJson<any>("/api/audit?limit=40"),
        apiJson<any[]>("/api/impact/history?limit=20"),
        apiJson<any[]>("/api/sim/services")
      ]);
      setOverview(ov);
      setEndpoints(eps);
      setDeps(dp);
      setAdapters(adp);
      setAuditData(aud);
      setImpactRuns(hist);
      setSimServices(sims);
      setSimSelections((prev) => {
        const next = { ...prev };
        for (const s of sims) {
          if (!next[s.service_id]) {
            next[s.service_id] = s.active_scenario || "baseline";
          }
        }
        return next;
      });

      const resolvedEp = targetEp || eps[0]?.endpoint_id || "";
      if (resolvedEp && !targetEp) {
        setSelectedEp(resolvedEp);
      }
      if (resolvedEp) {
        const obs = await apiJson<any[]>(
          `/api/observations?endpoint_id=${encodeURIComponent(resolvedEp)}&limit=10`
        );
        setObservations(obs);
      }
    } catch (e: any) {
      setNotice({ kind: "err", text: e.message });
    }
  }

  useEffect(() => {
    refreshAll();
  }, []);

  async function runAction(label: string, fn: () => Promise<void>) {
    setBusy(true);
    setNotice(null);
    try {
      await fn();
      if (label === "Save Baseline Fingerprint") {
        setHasFingerprintSaved(true);
      }
      await refreshAll();
      setNotice({ kind: "ok", text: `${label} succeeded` });
    } catch (e: any) {
      setNotice({ kind: "err", text: `${label} failed: ${e.message}` });
    } finally {
      setBusy(false);
    }
  }

  function handleSelectEndpoint(epId: string) {
    setSelectedEp(epId);
    refreshAll(epId);
  }

  return (
    <div className="workspace-shell">
      <a className="skip-link" href="#main-content">
        Skip to main content
      </a>
      <TopBar
        endpoints={endpoints}
        selectedEp={selectedEp}
        overview={overview}
        busy={busy}
        navOpen={navOpen}
        onToggleNav={() => setNavOpen((v) => !v)}
        onSelectEndpoint={handleSelectEndpoint}
        onRefresh={() => refreshAll()}
        onOpenAcademy={() => setAcademySignal((s) => s + 1)}
      />

      <div className="workspace-body">
        <NavRail
          activeNav={activeNav}
          open={navOpen}
          overview={overview}
          onSelect={(id) => {
            setActiveNav(id);
            setNavOpen(false);
            if (id === "audit") {
              setVisitedAudit(true);
            }
          }}
        />

        <main id="main-content" className="workspace-main">
          {busy && (
            <div className="banner">Working... executing request against APIResilience-X</div>
          )}

          {notice && (
            <div className={`banner ${notice.kind === "err" ? "err" : "ok"}`}>{notice.text}</div>
          )}

          {activeNav === "overview" && (
            <OverviewView
              overview={overview}
              endpoints={endpoints}
              selectedEp={selectedEp}
              observations={observations}
              diffReport={diffReport}
              deps={deps}
              simServices={simServices}
              impactRuns={impactRuns}
              adapters={adapters}
              onNavigate={setActiveNav}
              onSelectEndpoint={handleSelectEndpoint}
            />
          )}

          {activeNav === "topology" && (
            <TopologyView
              deps={deps}
              endpoints={endpoints}
              selectedEp={selectedEp}
              diffReport={diffReport}
              impactRuns={impactRuns}
              adapters={adapters}
              busy={busy}
              runAction={runAction}
            />
          )}

          {activeNav === "observability" && (
            <ObservabilityView
              endpoints={endpoints}
              selectedEp={selectedEp}
              observations={observations}
              busy={busy}
              runAction={runAction}
              onEndpointRegistered={async (epId) => {
                setSelectedEp(epId);
                await refreshAll(epId);
              }}
              onNotice={setNotice}
              setBusy={setBusy}
            />
          )}

          {activeNav === "drift" && (
            <DriftView
              selectedEp={selectedEp}
              observations={observations}
              diffReport={diffReport}
              busy={busy}
              runAction={runAction}
              onDiffReport={setDiffReport}
            />
          )}

          {activeNav === "impact" && (
            <ImpactView
              selectedEp={selectedEp}
              impactRuns={impactRuns}
              busy={busy}
              runAction={runAction}
            />
          )}

          {activeNav === "adapters" && (
            <AdaptersView
              selectedEp={selectedEp}
              adapters={adapters}
              observations={observations}
              diffReport={diffReport}
              actor={actor}
              onActorChange={setActor}
              busy={busy}
              runAction={runAction}
              onNavigate={setActiveNav}
            />
          )}

          {activeNav === "simulator" && (
            <SimulatorView
              simServices={simServices}
              simSelections={simSelections}
              onSelectScenario={(serviceId, scenario) =>
                setSimSelections((prev) => ({ ...prev, [serviceId]: scenario }))
              }
              busy={busy}
              runAction={runAction}
            />
          )}

          {activeNav === "audit" && <AuditView auditData={auditData} />}

          {activeNav === "docs" && <DocsView onNavigate={setActiveNav} />}
        </main>
      </div>

      <GuidedAcademy
        activeNav={activeNav}
        onNavigate={(id) => {
          setActiveNav(id);
          if (id === "audit") {
            setVisitedAudit(true);
          }
        }}
        externalOpenSignal={academySignal}
        lastError={notice?.kind === "err" ? notice.text : null}
        context={{
          endpointsCount: endpoints.length,
          observationsCount: observations.length,
          hasFingerprintSaved: hasFingerprintSaved || diffReport !== null,
          nodesCount: deps.nodes.length,
          edgesCount: deps.edges.length,
          hasActiveDriftSim: simServices.some(
            (s) => s.reachable && s.active_scenario && s.active_scenario !== "baseline"
          ),
          hasDiffReport: diffReport !== null,
          impactRunsCount: impactRuns.length,
          hasActiveAdapter: adapters.some((a) => a.proposal?.lifecycle_state === "ACTIVE"),
          visitedAudit,
          auditEntriesCount: auditData?.entries?.length ?? 0
        }}
      />
    </div>
  );
}
