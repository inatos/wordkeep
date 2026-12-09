export type SearchHit = {
  id?: string;
  path: string;
  heading?: string;
  heading_path?: string[];
  anchor?: string;
  kind?: string;
  root?: string;
  tags?: string[];
  start_line?: number;
  body?: string;
  content?: string;
  _formatted?: Record<string, string>;
};

export type OutlineSection = {
  heading: string;
  heading_level: number;
  heading_path?: string[];
  anchor: string;
  html_id: string;
  ordinal?: number;
  start_line?: number;
  end_line?: number;
};

export type PagePayload = {
  path: string;
  markdown?: string;
  html: string;
  outline?: OutlineSection[];
  tags?: string[];
};

export type TreeFile = {
  path: string;
  root?: string;
  kind?: string;
};

export type TreeNode = {
  name: string;
  path?: string;
  kind?: string;
  children?: TreeNode[];
};

export type TreePayload = {
  files?: TreeFile[];
  roots?: TreeNode[];
};

export type HealthPayload = {
  status: string;
  project_name?: string;
  read_only?: boolean;
  meilisearch?: unknown;
  index?: unknown;
  manifest?: { files?: number; chunks?: number };
  search_telemetry?: SearchTelemetry;
  retain_search_queries?: boolean;
  error?: string;
};

export type SearchTelemetry = {
  available?: boolean;
  searches?: number;
  no_results?: number;
  no_result_rate?: number;
  clicks?: number;
  avg_click_rank?: number | null;
  avg_latency_ms?: number;
  recent?: unknown[];
  retain_queries_note?: string;
};

export type GardenPayload = {
  files?: number;
  broken_links?: { source: string; heading?: string; raw?: string; target?: string }[];
  broken_count?: number;
  orphans?: { path: string; kind?: string }[];
  orphan_count?: number;
  duplicate_headings?: { path: string; heading?: string; anchor?: string; html_id?: string }[];
  duplicate_heading_count?: number;
  tags?: Record<string, number>;
};

export type RecentFile = {
  path: string;
  root?: string;
  kind?: string;
  mtime_ns?: number;
};

export type StatsPayload = Record<string, unknown>;

export type DashboardTool = {
  name: string;
  calls: number;
  calls_fmt?: string;
  avg_ms: number;
  trunc_count: number;
  error_count: number;
  invalid_count?: number;
  not_found_count?: number;
  low_yield_count?: number;
  baseline_tokens: number;
  baseline_fmt?: string;
  returned_tokens: number;
  returned_fmt?: string;
  saved: number;
  saved_fmt?: string;
  reduction_pct: number;
  bar?: string;
  inverted?: boolean;
  peak_saved?: number;
  peak_saved_fmt?: string;
  peak_ms?: number;
  last_ts?: number;
  last_ago?: string;
};

export type DashboardActivity = {
  ts?: number;
  ago: string;
  tool: string;
  elapsed_ms: number;
  baseline: number;
  returned: number;
  saved: number;
  outcome: string;
  reason?: string | null;
  baseline_fmt?: string;
  returned_fmt?: string;
  saved_fmt?: string;
};

export type DashboardSignal = {
  kind: string;
  label: string;
  value: string | number | null;
  detail?: string | null;
};

export type DashboardOptical = {
  calls?: number;
  fallback_calls?: number;
  avg_ratio?: number;
  avg_precision?: number;
  precision_samples?: number;
  enabled_hint?: string;
};

/** One projected card from a config-declared telemetry provider sidecar. */
export type ProviderCard = {
  kind: 'metric' | 'sparkline' | 'donut' | 'bar' | 'activity' | string;
  title: string;
  value?: string | number | null;
  detail?: string | null;
  series?: Array<{
    ts?: number;
    value?: number;
    label?: string;
    name?: string;
    ago?: string;
    tool?: string;
    outcome?: string;
    reason?: string;
    detail?: string;
    [key: string]: unknown;
  }>;
};

/** Opaque sidecar provider projected by /api/dashboard. */
export type ProviderPayload = {
  name: string;
  available: boolean;
  reason?: string | null;
  sidecar?: string;
  age_secs?: number;
  refresh_secs?: number;
  stale_secs?: number;
  ts?: number | string | null;
  cards?: ProviderCard[];
};

export type DashboardPayload = {
  available: boolean;
  message?: string;
  terminal_hint?: string;
  overview?: {
    calls: number;
    calls_fmt?: string;
    baseline_tokens: number;
    baseline_fmt?: string;
    returned_tokens: number;
    returned_fmt?: string;
    saved_tokens: number;
    saved_fmt?: string;
    reduction_pct: number;
    since_label?: string;
    window_label?: string;
    window_days?: number;
  };
  /** Optical Compression Tier counters (split from text-path tools). */
  optical?: DashboardOptical;
  tools?: DashboardTool[];
  activity?: DashboardActivity[];
  health?: { signals?: DashboardSignal[] };
  /** Config-declared telemetry providers (opaque JSON sidecars). */
  providers?: ProviderPayload[];
};

const API_BASE = `${import.meta.env.BASE_URL}api`;

async function parseJsonResponse<T>(res: Response, url: string): Promise<T> {
  const text = await res.text();
  if (!text) {
    throw new Error(
      res.ok
        ? `Empty response from ${url}`
        : `HTTP ${res.status} empty body from ${url} (rebuild/restart wordkeep-wiki if /api/dashboard is missing)`,
    );
  }
  let data: unknown;
  try {
    data = JSON.parse(text);
  } catch {
    throw new Error(`Non-JSON response from ${url} (HTTP ${res.status})`);
  }
  if (!res.ok) {
    throw new Error((data as { error?: string }).error || `HTTP ${res.status}`);
  }
  return data as T;
}

async function getJson<T>(url: string): Promise<T> {
  const res = await fetch(url);
  return parseJsonResponse<T>(res, url);
}

async function sendJson<T>(
  url: string,
  method: 'POST' | 'PUT',
  body: unknown,
  extraHeaders: Record<string, string> = {},
): Promise<T> {
  const res = await fetch(url, {
    method,
    headers: { 'Content-Type': 'application/json', ...extraHeaders },
    body: JSON.stringify(body),
  });
  return parseJsonResponse<T>(res, url);
}

async function postJson<T>(url: string, body: unknown): Promise<T> {
  return sendJson<T>(url, 'POST', body);
}

export function search(
  q: string,
  opts: { kind?: string; root?: string; tag?: string; limit?: number } = {},
) {
  const params = new URLSearchParams({ q });
  if (opts.kind) params.set('kind', opts.kind);
  if (opts.root) params.set('root', opts.root);
  if (opts.tag) params.set('tag', opts.tag);
  if (opts.limit) params.set('limit', String(opts.limit));
  return getJson<{
    hits?: SearchHit[];
    estimatedTotalHits?: number;
    processingTimeMs?: number;
    clientLatencyMs?: number;
  }>(`${API_BASE}/search?${params}`);
}

export function fetchPage(path: string) {
  return getJson<PagePayload>(`${API_BASE}/page?${new URLSearchParams({ path })}`);
}

export function savePage(path: string, markdown: string) {
  return sendJson<PagePayload>(`${API_BASE}/page`, 'PUT', { path, markdown });
}

export function fetchTree() {
  return getJson<TreePayload | TreeNode[]>(`${API_BASE}/tree`);
}

/** Normalize /api/tree payloads into a hierarchical sidebar tree. */
export function normalizeTree(payload: TreePayload | TreeNode[]): TreeNode[] {
  if (Array.isArray(payload)) return payload;
  if (payload.roots?.length) return payload.roots;
  return buildTreeFromFiles(payload.files ?? []);
}

export function buildTreeFromFiles(files: TreeFile[]): TreeNode[] {
  type MutableNode = TreeNode & { children: MutableNode[]; byName: Map<string, MutableNode> };
  const roots: MutableNode[] = [];
  const rootByName = new Map<string, MutableNode>();

  const ensureDir = (parent: Map<string, MutableNode>, list: MutableNode[], name: string) => {
    let node = parent.get(name);
    if (!node) {
      node = { name, children: [], byName: new Map() };
      parent.set(name, node);
      list.push(node);
    }
    return node;
  };

  const sorted = [...files].sort((a, b) => a.path.localeCompare(b.path));
  for (const file of sorted) {
    const parts = file.path.split('/').filter(Boolean);
    if (parts.length === 0) continue;
    let list = roots;
    let map = rootByName;
    for (let i = 0; i < parts.length - 1; i++) {
      const dir = ensureDir(map, list, parts[i]!);
      list = dir.children;
      map = dir.byName;
    }
    const leafName = parts[parts.length - 1]!;
    list.push({
      name: leafName,
      path: file.path,
      kind: file.kind,
      children: [],
      byName: new Map(),
    });
  }

  const strip = (nodes: MutableNode[]): TreeNode[] =>
    nodes.map(({ byName: _byName, children, ...rest }) => ({
      ...rest,
      children: children.length ? strip(children) : undefined,
    }));

  return strip(roots);
}

export function fetchBacklinks(path: string) {
  return getJson<{
    backlinks?: { path: string; heading?: string }[];
    links?: { path: string; heading?: string }[];
  }>(`${API_BASE}/backlinks?${new URLSearchParams({ path })}`);
}

export function fetchRecent(limit = 20) {
  return getJson<{ files?: RecentFile[] }>(`${API_BASE}/recent?${new URLSearchParams({ limit: String(limit) })}`);
}

export function fetchGarden() {
  return getJson<GardenPayload>(`${API_BASE}/garden`);
}

export function fetchHealth() {
  return getJson<HealthPayload>(`${API_BASE}/health`);
}

export function fetchStats() {
  return getJson<StatsPayload>(`${API_BASE}/stats`);
}

export function fetchDashboard() {
  return getJson<DashboardPayload>(`${API_BASE}/dashboard`);
}

export type IzakayaClaim = { path: string; symbols?: string[]; intent?: string };

export type IzakayaAgent = {
  agent_id: string;
  state: string;
  stale?: boolean;
  role?: string;
  task?: string;
  summary?: string;
  branch?: string;
  head?: string;
  worktree?: string;
  dirty_count?: number;
  claims?: IzakayaClaim[];
  blockers?: string[];
  checkpoint?: string | null;
  checkout_reason?: string | null;
  mas_session?: string | null;
  revision?: number;
  checked_in_at?: number;
  last_seen_at?: number;
  expires_at?: number;
};

export type IzakayaHandoff = {
  id: string;
  from: string;
  to: string;
  status: string;
  derived_status?: string;
  summary?: string;
  mas_session?: string | null;
  checkpoint?: string | null;
  created_at?: number;
  accepted_by?: string | null;
};

export type IzakayaMessage = {
  seq: number;
  from: string;
  to: string;
  body: string;
  acked?: boolean;
};

export type IzakayaEvent = {
  seq: number;
  kind: string;
  agent_id: string;
  ts: number;
  result?: string;
};

export type IzakayaFinding = { kind: string; detail: string };

export type IzakayaPayload = {
  available: boolean;
  empty?: boolean;
  message?: string;
  coordination_id?: string;
  seq?: number;
  journal_seq?: number;
  updated_at?: number;
  now?: number;
  active_policy?: string | null;
  malformed?: number;
  projection_behind?: boolean;
  counts?: {
    live_code: number;
    checked_in: number;
    suspended: number;
    checked_out: number;
    stale: number;
    handoffs_open: number;
  };
  agents?: IzakayaAgent[];
  handoffs?: IzakayaHandoff[];
  messages?: IzakayaMessage[];
  events?: IzakayaEvent[];
  findings?: IzakayaFinding[];
};

export function fetchIzakaya() {
  return getJson<IzakayaPayload>(`${API_BASE}/izakaya`);
}

export type SemifEvent = {
  ts?: number;
  id?: string;
  chosen?: string;
  scorer?: string;
  timing_us?: number;
  fallback?: boolean;
  cascade_source?: string;
  kind?: string;
};

export type SemifBakeoff = { value?: string; caption?: string };

export type SemifPayload = {
  available?: boolean;
  page_visible?: boolean;
  status?: Record<string, unknown> & {
    backend?: string;
    mode?: string;
    debias?: string;
    n_gpu_layers?: number;
    n_gpu_layers_used?: number;
    gguf?: string;
    gguf_verify?: string;
    gguf_loaded?: boolean;
    load_error?: string;
    cargo_feature?: boolean;
  };
  events?: SemifEvent[];
  bakeoff?: SemifBakeoff[];
};

export function fetchSemif() {
  return getJson<SemifPayload>(`${API_BASE}/semif`);
}

export type ShriftIdea = {
  slug: string;
  title: string;
  status: string;
  created?: string;
  touched?: string;
  tags?: string[];
  source?: string;
  links?: string[];
  archive_reason?: string;
  path: string;
  age_days?: number;
  freshness?: string;
  bookmarked?: boolean;
  body_preview?: string;
};

export type ShriftPayload = {
  available?: boolean;
  error?: string;
  ideas?: ShriftIdea[];
  stalest?: ShriftIdea[];
  dormant?: ShriftIdea[];
  review_queue?: ShriftIdea[];
  metrics?: {
    total?: number;
    bookmarked?: number;
    by_status?: Record<string, number>;
    by_freshness?: Record<string, number>;
    tag_histogram?: Record<string, number>;
  };
  ttl?: { fresh_days?: number; stale_days?: number; dormant_days?: number };
};

export function fetchShrift() {
  return getJson<ShriftPayload>(`${API_BASE}/shrift`);
}

export async function postShrift(path: string, body: Record<string, unknown>) {
  const res = await fetch(`${API_BASE}/shrift/${path}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
  if (!res.ok) {
    const text = await res.text();
    throw new Error(text || res.statusText);
  }
  return res.json();
}

export async function createShriftIdea(body: {
  title: string;
  body?: string;
  tags?: string[];
  source?: string;
}) {
  const res = await fetch(`${API_BASE}/shrift`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
  if (!res.ok) {
    const text = await res.text();
    throw new Error(text || res.statusText);
  }
  return res.json();
}

export type RuntimeRegion = {
  start?: string;
  end?: string;
  start_u64?: number;
  end_u64?: number;
  size?: number;
  kind?: string;
  path?: string | null;
  perm?: string;
  rss_bytes?: number;
};

export type RuntimeSnapshot = {
  available?: boolean;
  message?: string;
  token?: string;
  schema_version?: number;
  seq?: number;
  dropped?: number;
  source?: string;
  os?: string;
  pid?: number;
  name?: string;
  rss_bytes?: number | null;
  peak_rss_bytes?: number | null;
  committed_va_bytes?: number;
  quality?: Record<string, string>;
  capabilities?: Record<string, boolean>;
  attach_enabled?: boolean;
  cooperative?: boolean;
  capturing?: boolean;
  capture_id?: string;
  capture_truncated?: boolean;
  regions?: RuntimeRegion[];
  address_map?: {
    projection?: string;
    area_scale?: string;
    source_segments?: number;
    segments?: RuntimeRegion[];
  };
  kinds?: Record<string, number>;
  numa?: {
    quality?: string;
    dimm_quality?: string;
    detail?: string;
    dimms?: { label?: string; size_hint?: number; memory_controller?: string }[];
    nodes?: {
      id: number;
      cpulist?: string;
      distance?: string;
      mem_total_bytes?: number | null;
      mem_free_bytes?: number | null;
      dimms?: unknown[];
    }[];
  };
  pools?: { name: string; in_use: number; cap: number; quality?: string }[];
  flecs?: Record<string, number>;
  jolt?: Record<string, number>;
  frame?: Record<string, number | object>;
  hints?: { kind?: string; label?: string; detail?: string }[];
  timeline?: {
    seq?: number;
    ts_ns?: number;
    rss_bytes?: number | null;
    committed_va_bytes?: number | null;
    flecs_unused_bytes?: number | null;
    jolt_temp_used?: number | null;
    presented_ms?: number | null;
    hitch?: boolean;
  }[];
  lifetime?: {
    quality?: string;
    live_allocations?: number;
    live_bytes?: number;
    oldest_ms?: number;
    age_buckets?: { label: string; bytes: number; count: number }[];
  };
  locality?: {
    quality?: string;
    source?: string;
    coverage_start_ns?: number;
    samples?: number;
    dropped?: number;
    page_size?: number;
    hotspots?: {
      addr?: string;
      end?: string;
      samples?: number;
      weight?: number;
      misses?: number;
      thread?: string;
      symbol?: string;
      data_source?: string;
    }[];
  };
  gpu?: {
    quality?: string;
    particles?: number;
    particle_cap?: number;
    particle_ssbo_bytes?: number;
    dynamic_meshes_live?: number;
    dynamic_meshes_free?: number;
    mesh_slots_remaining?: number;
    portal_rt_bytes?: number;
    driver_dedicated_kb?: number;
    driver_available_kb?: number;
    driver_quality?: string;
  };
  budget?: {
    name?: string;
    ok?: boolean;
    checked?: number;
    unavailable?: number;
    quality?: string;
    violations?: {
      metric?: string;
      limit?: number | null;
      actual?: number | null;
      delta?: number | null;
      quality?: string;
    }[];
  };
  alloc_streams?: {
    name?: string;
    live_bytes?: number;
    allocs?: number;
    frees?: number;
  }[];
};

export type RuntimeDelta = {
  schema_version?: number;
  seq?: number;
  changed?: Partial<RuntimeSnapshot> & { map_dirty?: boolean };
};

export type RuntimeCapture = {
  id: string;
  bytes?: number;
  samples?: number | null;
  started_ns?: number | null;
  ended_ns?: number | null;
  truncated?: boolean;
  capturing?: boolean;
};

export type RuntimeCaptures = {
  captures: RuntimeCapture[];
  max_captures?: number;
  max_samples?: number;
};

export type RuntimeDiffMetric = {
  base: number | null;
  current: number | null;
  delta: number | null;
  quality?: string;
};

export type RuntimeDiff = {
  base: string;
  current: string;
  quality?: string;
  metrics?: Record<string, RuntimeDiffMetric>;
  pools?: { name: string; base: number; current: number; delta: number }[];
  kinds?: { name: string; base: number; current: number; delta: number }[];
};

let runtimeToken = '';

function runtimeHeaders(): Record<string, string> {
  return runtimeToken ? { 'X-Wordkeep-Runtime': runtimeToken } : {};
}

export async function fetchRuntime() {
  const res = await fetch(`${API_BASE}/runtime`, { headers: runtimeHeaders() });
  const data = await parseJsonResponse<RuntimeSnapshot>(res, `${API_BASE}/runtime`);
  if (data.token) runtimeToken = data.token;
  return data;
}

export function openRuntimeStream(
  onSnapshot: (snapshot: RuntimeSnapshot) => void,
  onDelta: (delta: RuntimeDelta) => void,
  onOpen: () => void,
  onError: () => void,
) {
  const source = new EventSource(`${API_BASE}/runtime/stream`);
  source.addEventListener('snapshot', (event) => {
    try {
      const snapshot = JSON.parse((event as MessageEvent<string>).data) as RuntimeSnapshot;
      if (snapshot.token) runtimeToken = snapshot.token;
      onSnapshot(snapshot);
    } catch {
      onError();
    }
  });
  source.addEventListener('delta', (event) => {
    try {
      onDelta(JSON.parse((event as MessageEvent<string>).data) as RuntimeDelta);
    } catch {
      onError();
    }
  });
  source.onopen = onOpen;
  source.onerror = onError;
  return () => source.close();
}

export function postRuntime<T>(url: string, body: unknown) {
  return sendJson<T>(url, 'POST', body, runtimeHeaders());
}

export function fetchRuntimeCaptures() {
  return getJson<RuntimeCaptures>(`${API_BASE}/runtime/captures`);
}

export function fetchSearchTelemetry() {
  return getJson<SearchTelemetry>(`${API_BASE}/search-telemetry`);
}

export function recordClick(rank: number) {
  return postJson<{ ok: boolean }>(`${API_BASE}/search-telemetry/click`, { rank });
}

export function snippetOf(hit: SearchHit): string {
  const formatted = hit._formatted?.content || hit._formatted?.body;
  if (formatted) return formatted;
  const raw = hit.content || hit.body || '';
  return raw.length > 280 ? `${raw.slice(0, 280)}…` : raw;
}

export function htmlIdForAnchor(anchor?: string): string {
  return (anchor || '').replace(/#/g, '-');
}

export type ElucifiaTurn = {
  role: string;
  content: string;
  /** Model tag that produced / accompanied this turn. */
  model?: string;
  mood?: string;
  thoughts?: string;
  salience?: string;
  tok_per_sec?: number;
  latency_ms?: number;
  context_refs?: string[];
};

export type ElucifiaBranch = {
  id: string;
  name: string;
  parent_id?: string;
  turn_count?: number;
};

export type ElucifiaThread = {
  id: string;
  title?: string;
  model?: string;
  group_id?: string;
  tags?: string[];
  current_branch?: string;
  branches?: ElucifiaBranch[];
  turns?: ElucifiaTurn[];
  turn_count?: number;
  updated?: string;
};

export type ElucifiaTrainQueueEntry = {
  id?: string;
  job?: string;
  status?: string;
  handoff_slugs?: string[];
  corpus_fnv?: string;
  n_sft?: number;
  n_dpo?: number;
  n_triples?: number;
  n_gold?: number;
  task_id?: string;
  note?: string;
};

export type ElucifiaTrainQueue = {
  schema?: string;
  pending?: number;
  submitted?: number;
  done?: number;
  failed?: number;
  jobs_live?: boolean;
  copper_prefers_peer?: boolean;
  open_id?: string;
  last_task_id?: string;
  last_error?: string;
  entries_pending?: ElucifiaTrainQueueEntry[];
  outbox?: string;
  mirror?: string;
};

export type ElucifiaJobReceipt = {
  loss_first?: number;
  loss_last?: number;
  steps_ran?: number;
  gguf_fresh?: boolean;
  quantized?: boolean;
  ollama_created?: boolean;
  gguf_bytes?: number;
  train_mode?: string;
  blocked_reason?: string;
  wsp_stage?: string;
  wsp_verdict?: string;
  wsp_alpha?: number;
  wsp_slot_pct?: number;
  wsp_target_delta?: number;
  wsp_keep_kl?: number;
};

export type ElucifiaWspStage = {
  stage_index?: number;
  stage?: string;
  claimed_slots?: string[];
  alpha?: number;
  artifact_sha256?: string;
  adapter_dir?: string;
  parent_sha256?: string;
};

export type ElucifiaWsp = {
  job?: string;
  ledger?: string;
  active_stage?: number | string | null;
  n_stages?: number;
  stages?: ElucifiaWspStage[];
  receipt?: ElucifiaJobReceipt & Record<string, unknown>;
};

export type ElucifiaStatus = {
  name?: string;
  model?: string;
  models?: string[];
  peer_up?: boolean;
  chat_lane?: string;
  mood?: string;
  voice?: string;
  voice_lane?: string;
  lora_pairs?: number;
  dpo_pairs?: number;
  memory?: { episodic?: number; semantic?: number; procedural?: number; dreams?: number };
  train_queue?: ElucifiaTrainQueue;
  wsp?: ElucifiaWsp;
  lora_runtime_endpoint?: string;
  frontier_runtime_endpoint?: string;
  rlsf?: {
    triples?: number;
    dpo?: number;
    sft?: number;
    gold?: number;
    engram_entries?: number;
  };
  error?: string;
};

export type ElucifiaPeerEvent = {
  seq?: number;
  at_ms?: number;
  source?: string;
  line?: string;
  work_id?: number;
  lane?: string;
  excerpt?: string;
  method?: string;
  path?: string;
  status?: number;
  dur_ms?: number;
  phase?: string;
};

export type ElucifiaWorkRow = {
  seq: number;
  at_ms: number;
  source: string;
  line: string;
  work_id: number;
  lane: string;
  excerpt: string;
  method: string;
  path: string;
  status: number;
  dur_ms: number;
  phase: string;
};

export type ElucifiaPeer = {
  reachable?: boolean;
  ollama_up?: boolean;
  model?: string;
  menu_model?: string;
  context?: number;
  vram_used_mib?: number;
  vram_total_mib?: number;
  gpu_pct?: number;
  reconcile?: string;
  events?: ElucifiaPeerEvent[];
  kind?: string;
  gen?: number;
  line?: string;
  seq?: number;
  at_ms?: number;
  source?: string;
  work_id?: number;
  lane?: string;
  excerpt?: string;
  method?: string;
  path?: string;
  status?: number;
  dur_ms?: number;
  phase?: string;
};

export type ElucifiaJob = {
  name: string;
  status?: string;
  artifact?: string;
  note?: string;
  task_id?: string;
  safe_mesh?: boolean;
  receipt?: ElucifiaJobReceipt;
};

export function fetchElucifiaStatus() {
  return getJson<ElucifiaStatus>(`${API_BASE}/elucifia/status`);
}

export function fetchElucifiaModels() {
  return getJson<{ models?: string[]; default?: string }>(`${API_BASE}/elucifia/models`);
}

export function fetchElucifiaPeer() {
  return getJson<ElucifiaPeer>(`${API_BASE}/elucifia/peer`);
}

export function elucifiaPeerEventsUrl() {
  return `${API_BASE}/elucifia/peer/events`;
}

export function fetchElucifiaThreads() {
  return getJson<{ threads: ElucifiaThread[] }>(`${API_BASE}/elucifia/threads`);
}

export function fetchElucifiaJobs() {
  return getJson<{ jobs: ElucifiaJob[] }>(`${API_BASE}/elucifia/jobs`);
}

export function postElucifia<T>(route: string, body: Record<string, unknown>) {
  return postJson<T>(`${API_BASE}/elucifia/${route}`, body);
}

export function fetchElucifiaWsp() {
  return getJson<ElucifiaWsp>(`${API_BASE}/elucifia/wsp`);
}

export function postElucifiaWsp<T = ElucifiaWsp>(body: Record<string, unknown>) {
  return postJson<T>(`${API_BASE}/elucifia/wsp`, body);
}
