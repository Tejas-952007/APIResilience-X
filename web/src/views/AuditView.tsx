import { StatusBadge } from "../components/StatusBadge";

interface AuditViewProps {
  auditData: any | null;
}

export function AuditView({ auditData }: AuditViewProps) {
  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">Audit &amp; Evidence</h1>
          <p className="page-subtitle">
            Cryptographic hash-chained audit entries and transactional SQLite outbox delivery state.
          </p>
        </div>
      </div>

      {!auditData ? (
        <div className="panel">
          <p className="mono muted">Loading audit log and outbox state...</p>
        </div>
      ) : (
        <>
          <div className="panel" data-tour="audit-log">
            <div className="panel-header">
              <h2 className="panel-title">
                Hash-Chained Audit Log ({auditData.chain_verified ? "VERIFIED" : "BROKEN"})
              </h2>
            </div>
            <div className="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th>Seq</th>
                    <th>Action</th>
                    <th>Actor</th>
                    <th>Resource</th>
                    <th>Timestamp (UTC)</th>
                    <th>Entry Hash</th>
                  </tr>
                </thead>
                <tbody>
                  {auditData.entries.map((e: any) => (
                    <tr key={e.seq_no}>
                      <td className="mono nowrap">#{e.seq_no}</td>
                      <td className="mono nowrap">{e.action}</td>
                      <td className="mono nowrap">{e.actor}</td>
                      <td className="mono">{e.resource_id}</td>
                      <td className="mono nowrap">
                        {e.timestamp_utc_ms
                          ? new Date(e.timestamp_utc_ms).toISOString().replace("T", " ").slice(0, 19)
                          : "-"}
                      </td>
                      <td className="mono nowrap">{e.entry_hash.slice(0, 16)}...</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>

          <div className="panel">
            <div className="panel-header">
              <h2 className="panel-title">Transactional Audit Outbox</h2>
            </div>
            <div className="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th>Outbox ID</th>
                    <th>Status</th>
                    <th>Attempts</th>
                    <th>Last Error</th>
                  </tr>
                </thead>
                <tbody>
                  {auditData.outbox.map((o: any) => (
                    <tr key={o.outbox_id}>
                      <td className="mono">{o.outbox_id}</td>
                      <td>
                        <StatusBadge status={o.status} />
                      </td>
                      <td className="mono">{o.attempts}</td>
                      <td className="mono">{o.last_error ?? "-"}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </>
      )}
    </>
  );
}
