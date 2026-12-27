export async function apiJson<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, {
    headers: { "Content-Type": "application/json" },
    ...init
  });
  const text = await res.text();
  let data: any = null;
  if (text.trim().length > 0) {
    try {
      data = JSON.parse(text);
    } catch {
      if (!res.ok) {
        throw new Error(`HTTP ${res.status}: ${text.slice(0, 200)}`);
      }
      throw new Error(`Invalid JSON response from server (HTTP ${res.status})`);
    }
  }
  if (!res.ok) {
    throw new Error(data?.error || `HTTP ${res.status} ${res.statusText || "Request failed"}`.trim());
  }
  if (data === null) {
    throw new Error(`Empty response body from server (HTTP ${res.status})`);
  }
  return data as T;
}
