export type NavId =
  | "overview"
  | "topology"
  | "observability"
  | "drift"
  | "impact"
  | "adapters"
  | "simulator"
  | "audit"
  | "docs";

export interface Overview {
  endpoints_count: number;
  dependency_nodes_count: number;
  dependency_edges_count: number;
  impact_runs_count: number;
  adapters_count: number;
  active_adapters_count: number;
  audit_chain_verified: boolean;
  audit_chain_seq: number | null;
  pending_outbox_count: number;
  dead_letter_count: number;
}

export interface Endpoint {
  endpoint_id: string;
  service_name: string;
  method: string;
  path_template: string;
  base_url: string;
}

export interface PendingConfirm {
  title: string;
  target: string;
  consequence: string;
  danger?: boolean;
  onConfirm: () => Promise<void>;
}

export type Notice = { kind: "ok" | "err"; text: string } | null;

export type RunActionFn = (label: string, fn: () => Promise<void>) => Promise<void>;
