import { useEffect, useState } from "react";
import {
  ACADEMY_MISSIONS,
  ACADEMY_STORAGE_KEY,
  AcademyStateContext,
  PersistedAcademyState,
  advanceAcademyStep,
  backAcademyStep,
  canAdvanceMission,
  isMissionComplete,
  parsePersistedAcademyState,
  reconcileAcademyState,
  restartAcademy,
  skipAcademyStep
} from "../academy/engine";
import { NavId } from "../types";

export type { AcademyStateContext };

interface GuidedAcademyProps {
  activeNav: NavId;
  onNavigate: (id: NavId) => void;
  context: AcademyStateContext;
  externalOpenSignal: number;
  lastError: string | null;
}

export function GuidedAcademy({
  activeNav,
  onNavigate,
  context,
  externalOpenSignal,
  lastError
}: GuidedAcademyProps) {
  const [state, setState] = useState<PersistedAcademyState>(() => {
    try {
      return parsePersistedAcademyState(localStorage.getItem(ACADEMY_STORAGE_KEY));
    } catch {
      return parsePersistedAcademyState(null);
    }
  });
  const [reconcilePaused, setReconcilePaused] = useState<boolean>(false);
  const [spotRect, setSpotRect] = useState<{
    top: number;
    left: number;
    width: number;
    height: number;
  } | null>(null);
  const [dockLeft, setDockLeft] = useState<boolean>(false);

  useEffect(() => {
    try {
      localStorage.setItem(ACADEMY_STORAGE_KEY, JSON.stringify(state));
    } catch {
      // Ignore storage quota errors
    }
  }, [state]);

  useEffect(() => {
    if (externalOpenSignal > 0) {
      setReconcilePaused(false);
      setState((prev) => ({
        ...prev,
        dismissedWelcome: true,
        active: true
      }));
    }
  }, [externalOpenSignal]);

  // Reconcile progress with real backend state without auto-advancing the step index
  useEffect(() => {
    if (!state.active || reconcilePaused) return;
    setState((prev) => reconcileAcademyState(prev, context));
  }, [state.active, reconcilePaused, context]);

  const mission = ACADEMY_MISSIONS[Math.min(state.stepIndex, ACADEMY_MISSIONS.length - 1)];
  const target = mission.resolveTarget(context);

  // Navigate to the mission's view when the active step or target view changes
  useEffect(() => {
    if (state.active && activeNav !== target.nav) {
      onNavigate(target.nav);
    }
  }, [state.active, state.stepIndex, target.nav]);

  // Measure target element, scroll into view, and avoid card overlap
  useEffect(() => {
    if (!state.active || activeNav !== target.nav) {
      setSpotRect(null);
      return;
    }

    let scrolled = false;
    function measure() {
      const el = document.querySelector(`[data-tour="${target.tourTarget}"]`);
      if (!el) {
        setSpotRect(null);
        setDockLeft(false);
        return;
      }
      if (!scrolled) {
        scrolled = true;
        el.scrollIntoView({ block: "center", behavior: "smooth" });
      }
      const r = el.getBoundingClientRect();
      const top = Math.max(4, r.top - 6);
      const left = Math.max(4, r.left - 6);
      const width = r.width + 12;
      const height = r.height + 12;
      setSpotRect({ top, left, width, height });

      const overlapsBottomRight =
        left + width > window.innerWidth - 430 && top + height > window.innerHeight - 400;
      setDockLeft(overlapsBottomRight);
    }

    const timer = window.setTimeout(measure, 90);
    window.addEventListener("resize", measure);
    window.addEventListener("scroll", measure, true);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("resize", measure);
      window.removeEventListener("scroll", measure, true);
    };
  }, [state.active, state.stepIndex, activeNav, target.nav, target.tourTarget]);

  // Escape key exits active tour cleanly
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.key === "Escape" && state.active) {
        setState((prev) => ({ ...prev, active: false }));
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [state.active]);

  // First-visit welcome screen
  if (!state.dismissedWelcome && !state.active) {
    return (
      <div className="academy-welcome-backdrop" role="dialog" aria-label="Welcome to APIResilience-X">
        <div className="academy-welcome-card">
          <div className="badge info" style={{ marginBottom: 10 }}>
            GUIDED ACADEMY · 7 MISSIONS
          </div>
          <h2 style={{ margin: "0 0 8px", fontSize: 20 }}>Welcome to APIResilience-X</h2>
          <p className="muted" style={{ margin: "0 0 16px" }}>
            Learn how APIResilience-X observes live APIs, detects undocumented drift, maps
            downstream impact, and verifies safe recovery adapters — step by step using real
            backend controls.
          </p>
          <div className="row">
            <button
              type="button"
              className="primary"
              onClick={() => {
                setReconcilePaused(false);
                setState((prev) => ({
                  ...prev,
                  dismissedWelcome: true,
                  active: true,
                  stepIndex: 0
                }));
                onNavigate(ACADEMY_MISSIONS[0].resolveTarget(context).nav);
              }}
            >
              Start Guided Academy
            </button>
            <button
              type="button"
              onClick={() => setState((prev) => ({ ...prev, dismissedWelcome: true }))}
            >
              Explore on My Own
            </button>
          </div>
        </div>
      </div>
    );
  }

  if (!state.active) return null;

  const currentDone = isMissionComplete(mission, state, context);
  const nextEnabled = canAdvanceMission(state, context);
  const allDone = ACADEMY_MISSIONS.every((m) => isMissionComplete(m, state, context));

  return (
    <>
      {spotRect && (
        <div
          className="academy-spotlight"
          aria-hidden="true"
          style={{
            top: spotRect.top,
            left: spotRect.left,
            width: spotRect.width,
            height: spotRect.height
          }}
        />
      )}

      <aside
        className={`academy-card ${dockLeft ? "dock-left" : ""}`}
        role="dialog"
        aria-label={`Guided Academy Mission ${mission.id} of ${ACADEMY_MISSIONS.length}`}
        aria-live="polite"
      >
        <div className="row" style={{ justifyContent: "space-between", marginBottom: 8 }}>
          <span className="mono" style={{ color: "var(--accent)", fontWeight: 700, fontSize: 12 }}>
            MISSION {mission.id} OF {ACADEMY_MISSIONS.length}
          </span>
          <div className="row">
            <span className={currentDone ? "badge ok" : "badge warn"}>
              {currentDone ? "COMPLETED" : "ACTION REQUIRED"}
            </span>
            <button
              type="button"
              aria-label="Exit Guided Academy"
              onClick={() => setState((prev) => ({ ...prev, active: false }))}
            >
              Exit
            </button>
          </div>
        </div>

        <div className="academy-progress" aria-hidden="true">
          {ACADEMY_MISSIONS.map((m, idx) => {
            const done = isMissionComplete(m, state, context);
            const skipped = !done && state.skippedIds.includes(m.id);
            return (
              <span
                key={m.id}
                className={`academy-pip ${
                  done
                    ? "done"
                    : idx === state.stepIndex
                    ? "current"
                    : skipped
                    ? "skipped"
                    : ""
                }`}
              />
            );
          })}
        </div>

        <h3 style={{ margin: "10px 0 4px", fontSize: 15 }}>{mission.title}</h3>
        <div className="muted" style={{ fontSize: 12, marginBottom: 8 }}>
          {mission.objective}
        </div>

        <div style={{ fontSize: 13, marginBottom: 6 }}>
          <strong>What to do:</strong> {mission.whatToDo}
        </div>
        <div className="muted" style={{ fontSize: 12, marginBottom: 6 }}>
          <strong>Expected result:</strong> {mission.expectedResult}
        </div>
        <div className="muted" style={{ fontSize: 12, marginBottom: 10 }}>
          <strong>Why it matters:</strong> {mission.whyItMatters}
        </div>

        {activeNav !== target.nav && (
          <div className="banner info" style={{ marginBottom: 10 }}>
            <div>This mission takes place in another view.</div>
            <button
              type="button"
              style={{ marginTop: 6 }}
              onClick={() => onNavigate(target.nav)}
            >
              Go to Mission View
            </button>
          </div>
        )}

        {activeNav === target.nav && !spotRect && (
          <div className="banner info" style={{ marginBottom: 10 }}>
            Target control (<span className="mono">{target.tourTarget}</span>) is not visible right
            now — check above or scroll the workspace.
          </div>
        )}

        {lastError && (
          <div className="banner err" style={{ marginBottom: 10 }}>
            <div>
              <strong>Action failed:</strong> {lastError}
            </div>
            <div style={{ marginTop: 4 }}>{mission.errorGuidance}</div>
          </div>
        )}

        {allDone && (
          <div className="banner ok" style={{ marginBottom: 10 }}>
            All 7 missions verified against live backend state.
          </div>
        )}

        <div className="row" style={{ justifyContent: "space-between" }}>
          <div className="row">
            <button
              type="button"
              disabled={state.stepIndex === 0}
              onClick={() => setState((prev) => backAcademyStep(prev))}
            >
              Back
            </button>
            <button
              type="button"
              className="primary"
              disabled={!nextEnabled}
              title={
                nextEnabled
                  ? "Advance to next mission"
                  : "Complete the required real action to unlock Next"
              }
              onClick={() => {
                setReconcilePaused(false);
                setState((prev) => advanceAcademyStep(prev, context));
              }}
            >
              Next
            </button>
          </div>
          <div className="row">
            <button
              type="button"
              onClick={() => {
                setReconcilePaused(false);
                setState((prev) => skipAcademyStep(prev));
              }}
            >
              Skip
            </button>
            <button
              type="button"
              onClick={() => {
                setReconcilePaused(true);
                const fresh = restartAcademy();
                setState(fresh);
                onNavigate(ACADEMY_MISSIONS[0].resolveTarget(context).nav);
              }}
            >
              Restart
            </button>
          </div>
        </div>
      </aside>
    </>
  );
}
