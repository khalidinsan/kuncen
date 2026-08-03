import { useEffect, useState, type CSSProperties } from "react";
import {
  Activity,
  AlertTriangle,
  DollarSign,
  Gauge,
  HeartPulse,
  RefreshCw,
  Wallet,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Toast } from "../../components/Toast";

type Overall = {
  total_requests: number;
  successful: number;
  failed: number;
  error_rate: number;
  tokens_in: number;
  tokens_out: number;
  cache_read: number;
  cost: number;
  cache_rate: number;
};

type Stats = { overall: Overall };

type ModelStat = {
  model: string;
  provider: string;
  requests: number;
  errors: number;
  error_rate: number;
  tokens_in: number;
  tokens_out: number;
  cost: number;
  avg_tokens_per_sec: number | null;
};

type PluginHealth = {
  name: string;
  status: string;
  message: string;
};

type ObservState = {
  stats: Stats | null;
  models: ModelStat[];
  plugins: PluginHealth[];
  usage_summary: unknown | null;
  error: string | null;
};

async function loadState(): Promise<ObservState> {
  return invoke<ObservState>("omp_observ", { profile: null });
}

async function loadUsage(): Promise<ObservState> {
  return invoke<ObservState>("omp_observ_usage", { profile: null });
}

const fmt = new Intl.NumberFormat();

function pct(v: number | undefined): string {
  return v == null ? "—" : `${(v * 100).toFixed(2)}%`;
}

function cost(v: number | undefined): string {
  if (v == null) return "—";
  return `$${v.toLocaleString(undefined, {
    maximumFractionDigits: 4,
  })}`;
}

function pluginBadge(status: string): "ok" | "warn" | "off" {
  const s = status.toLowerCase();
  if (s === "ok" || s === "healthy" || s === "pass" || s === "active") {
    return "ok";
  }
  if (s.includes("warn") || s.includes("degrad") || s.includes("slow")) {
    return "warn";
  }
  return "off";
}

const thStyle: CSSProperties = {
  textAlign: "left",
  fontSize: 11,
  fontWeight: 600,
  color: "var(--text-dim)",
  padding: "6px 10px",
  borderBottom: "1px solid var(--border)",
};
const tdStyle: CSSProperties = {
  fontSize: 12,
  padding: "6px 10px",
  borderBottom: "1px solid var(--border)",
  fontVariantNumeric: "tabular-nums",
};

export function ObservabilityTab() {
  const [data, setData] = useState<ObservState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [usage, setUsage] = useState<string | null>(null);
  const [usageError, setUsageError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [usageLoading, setUsageLoading] = useState(false);

  useEffect(() => {
    let alive = true;
    loadState()
      .then((d) => alive && setData(d))
      .catch((e) => alive && setError(String(e)))
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
  }, []);

  async function refresh() {
    setError(null);
    setLoading(true);
    try {
      setData(await loadState());
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  async function showUsage() {
    setUsageError(null);
    setUsageLoading(true);
    try {
      const st = await loadUsage();
      setUsage(
        st.usage_summary != null
          ? JSON.stringify(st.usage_summary, null, 2)
          : (st.error ?? "(no usage data)")
      );
    } catch (e) {
      setUsageError(String(e));
    } finally {
      setUsageLoading(false);
    }
  }

  const o = data?.stats?.overall;

  if (loading && !data) {
    return <div className="empty">Loading OMP observability…</div>;
  }

  return (
    <div>
      <Toast message={error} onClose={() => setError(null)} />
      <Toast message={usageError} onClose={() => setUsageError(null)} />

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>
              <Activity
                size={15}
                strokeWidth={1.75}
                style={{ display: "inline", verticalAlign: "-2px", marginRight: 6 }}
              />
              Observability
            </h2>
          </div>
          <div className="btn-row">
            <button className="btn" type="button" onClick={showUsage} disabled={usageLoading}>
              <Wallet size={14} strokeWidth={1.75} />
              {usageLoading ? "Loading…" : "Usage limits"}
            </button>
            <button className="btn" type="button" onClick={refresh}>
              <RefreshCw size={14} strokeWidth={1.75} />
              Refresh
            </button>
          </div>
        </div>

        <div className="stats">
          <div className="stat">
            <div className="label">
              <Gauge size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Requests
            </div>
            <div className="value small">{o ? fmt.format(o.total_requests) : "—"}</div>
          </div>
          <div className="stat">
            <div className="label">
              <AlertTriangle size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Error rate
            </div>
            <div className="value small">{o ? pct(o.error_rate) : "—"}</div>
          </div>
          <div className="stat">
            <div className="label">
              <Activity size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Tokens in / out
            </div>
            <div className="value small">
              {o
                ? `${fmt.format(o.tokens_in)} / ${fmt.format(o.tokens_out)}`
                : "—"}
            </div>
          </div>
          <div className="stat">
            <div className="label">
              <HeartPulse size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Cache read
            </div>
            <div className="value small">
              {o ? fmt.format(o.cache_read) : "—"}
              {o ? <span className="muted"> · {pct(o.cache_rate)}</span> : null}
            </div>
          </div>
          <div className="stat">
            <div className="label">
              <DollarSign size={12} strokeWidth={1.75} style={{ marginRight: 4 }} />
              Total cost
            </div>
            <div className="value small">{o ? cost(o.cost) : "—"}</div>
          </div>
        </div>

        {data?.error && <div className="error-banner">{data.error}</div>}

        {usage && (
          <div className="field full" style={{ marginTop: 14 }}>
            <div style={{ marginBottom: 6 }}>
              <strong style={{ fontSize: 13 }}>
                <Wallet size={13} strokeWidth={1.75} style={{ verticalAlign: "-2px", marginRight: 4 }} />
                Usage limits
              </strong>
            </div>
            <pre className="pre">{usage}</pre>
          </div>
        )}
      </div>

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>
              <Gauge
                size={15}
                strokeWidth={1.75}
                style={{ display: "inline", verticalAlign: "-2px", marginRight: 6 }}
              />
              Per-model usage
            </h2>
          </div>
        </div>
        {!data?.models.length ? (
          <div className="empty">No model stats yet.</div>
        ) : (
          <div style={{ overflow: "auto" }}>
            <table style={{ borderCollapse: "collapse", width: "100%" }}>
              <thead>
                <tr>
                  <th style={thStyle}>Model</th>
                  <th style={thStyle}>Requests</th>
                  <th style={thStyle}>Error rate</th>
                  <th style={thStyle}>Tokens in</th>
                  <th style={thStyle}>Tokens out</th>
                  <th style={thStyle}>Cost</th>
                </tr>
              </thead>
              <tbody>
                {data.models.map((m) => (
                  <tr key={`${m.provider}:${m.model}`}>
                    <td style={tdStyle}>
                      <strong>{m.model}</strong>
                      {m.provider ? (
                        <span className="badge" style={{ marginLeft: 6 }}>
                          {m.provider}
                        </span>
                      ) : null}
                    </td>
                    <td style={tdStyle}>{fmt.format(m.requests)}</td>
                    <td style={tdStyle}>{pct(m.error_rate)}</td>
                    <td style={tdStyle}>{fmt.format(m.tokens_in)}</td>
                    <td style={tdStyle}>{fmt.format(m.tokens_out)}</td>
                    <td style={tdStyle}>{cost(m.cost)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      <div className="panel">
        <div className="panel-header">
          <div>
            <h2>
              <HeartPulse
                size={15}
                strokeWidth={1.75}
                style={{ display: "inline", verticalAlign: "-2px", marginRight: 6 }}
              />
              Plugin health
            </h2>
          </div>
        </div>
        {!data?.plugins.length ? (
          <div className="empty">No plugins checked.</div>
        ) : (
          <div style={{ overflow: "auto" }}>
            <table style={{ borderCollapse: "collapse", width: "100%" }}>
              <thead>
                <tr>
                  <th style={thStyle}>Plugin</th>
                  <th style={thStyle}>Status</th>
                  <th style={thStyle}>Message</th>
                </tr>
              </thead>
              <tbody>
                {data.plugins.map((p, i) => (
                  <tr key={`${p.name}:${i}`}>
                    <td style={tdStyle}>
                      <strong>{p.name}</strong>
                    </td>
                    <td style={tdStyle}>
                      <span className={`badge ${pluginBadge(p.status)}`}>
                        {p.status || "unknown"}
                      </span>
                    </td>
                    <td style={tdStyle} className="sub">
                      {p.message}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}