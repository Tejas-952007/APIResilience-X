export function statusBadgeClass(status: string): string {
  const s = status.toUpperCase();
  if (
    s.includes("FULLY_PROTECTED") ||
    s.includes("NON_BREAKING") ||
    s === "ACTIVE" ||
    s === "DELIVERED" ||
    s === "PASSED" ||
    s === "SUCCESS" ||
    s === "ONLINE" ||
    s === "BASELINE" ||
    s.startsWith("AUDIT OK")
  ) {
    return "badge ok";
  }
  if (
    s.includes("HARD_BREAKING") ||
    s.includes("UNPROTECTED") ||
    s === "REJECTED" ||
    s === "FAILED" ||
    s === "DEAD_LETTER" ||
    s === "OFFLINE" ||
    s === "BROKEN"
  ) {
    return "badge bad";
  }
  if (s.includes("HISTORICAL") || s.includes("SNAPSHOT")) {
    return "badge info";
  }
  return "badge warn";
}

export function StatusBadge({ status }: { status: string }) {
  return <span className={statusBadgeClass(status)}>{status}</span>;
}
