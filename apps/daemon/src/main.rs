use std::{
    net::SocketAddr,
    path::PathBuf,
    str::FromStr,
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow};
use axum::{
    Json, Router,
    body::Body,
    extract::{
        Path, Query, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::Utc;
use clap::Parser;
use include_dir::{Dir, include_dir};
use metrics_core::{Capabilities, HistoryBuffer, MetricsCollector, MetricsFrame};
use serde::{Deserialize, Serialize};
use tokio::{net::TcpListener, sync::broadcast};
use tracing::{info, warn};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

static STATIC_DIR: Dir<'_> = include_dir!("$OUT_DIR/static");

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppConfig {
    pub bind: SocketAddr,
    pub interval_ms: u64,
    pub retention_seconds: u64,
    pub auth_token: Option<String>,
    pub process_limit: usize,
    pub enable_prometheus: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            bind: SocketAddr::from(([127, 0, 0, 1], 7319)),
            interval_ms: 1000,
            retention_seconds: 900,
            auth_token: None,
            process_limit: 12,
            enable_prometheus: false,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
struct PartialConfig {
    bind: Option<String>,
    interval_ms: Option<u64>,
    retention_seconds: Option<u64>,
    auth_token: Option<String>,
    process_limit: Option<usize>,
    enable_prometheus: Option<bool>,
}

#[derive(Debug, Parser)]
#[command(
    name = "miracle-dashboard",
    about = "A lightweight cross-platform system dashboard"
)]
struct Cli {
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    #[arg(long, value_name = "ADDR")]
    bind: Option<String>,
    #[arg(long, value_name = "MS")]
    interval_ms: Option<u64>,
    #[arg(long, value_name = "SECONDS")]
    retention_seconds: Option<u64>,
    #[arg(long, value_name = "TOKEN")]
    auth_token: Option<String>,
    #[arg(long, value_name = "COUNT")]
    process_limit: Option<usize>,
    #[arg(long)]
    enable_prometheus: Option<bool>,
}

#[derive(Clone)]
struct AppState {
    config: AppConfig,
    started_at: Instant,
    snapshot: Arc<RwLock<Option<MetricsFrame>>>,
    history: Arc<RwLock<HistoryBuffer>>,
    capabilities: Arc<RwLock<Option<Capabilities>>>,
    sender: broadcast::Sender<MetricsFrame>,
}

#[derive(Debug, Deserialize)]
struct AuthQuery {
    token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct HistoryQuery {
    window: Option<String>,
    token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct StreamQuery {
    interval_ms: Option<u64>,
    token: Option<String>,
}

#[derive(Debug, Serialize)]
struct HealthResponse {
    ok: bool,
    version: &'static str,
    uptime_seconds: u64,
    has_snapshot: bool,
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            EnvFilter::new("miracle_dashboard=info,daemon=info,tower_http=warn")
        }))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let cli = Cli::parse();
    let config = load_config(cli)?;
    if is_public_bind(&config.bind) && config.auth_token.is_none() {
        warn!(
            bind = %config.bind,
            "dashboard is reachable outside localhost without MIRACLE_AUTH_TOKEN or --auth-token"
        );
    }

    let (sender, _) = broadcast::channel(32);
    let stop = Arc::new(AtomicBool::new(false));
    let state = AppState {
        history: Arc::new(RwLock::new(HistoryBuffer::new(Duration::from_secs(
            config.retention_seconds,
        )))),
        snapshot: Arc::new(RwLock::new(None)),
        capabilities: Arc::new(RwLock::new(None)),
        sender,
        started_at: Instant::now(),
        config: config.clone(),
    };

    let sampler = spawn_sampler(state.clone(), stop.clone());
    let app = router(state.clone());
    let listener = TcpListener::bind(config.bind)
        .await
        .with_context(|| format!("bind {}", config.bind))?;
    info!("Miracle Dashboard listening on http://{}", config.bind);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal(stop.clone()))
        .await
        .context("serve dashboard")?;

    stop.store(true, Ordering::Relaxed);
    let _ = sampler.join();
    Ok(())
}

fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/capabilities", get(capabilities))
        .route("/api/v1/snapshot", get(snapshot))
        .route("/api/v1/history", get(history))
        .route("/api/v1/stream", get(stream))
        .route("/metrics", get(prometheus))
        .route("/", get(index))
        .route("/{*path}", get(static_asset))
        .with_state(state)
}

fn spawn_sampler(state: AppState, stop: Arc<AtomicBool>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let interval = Duration::from_millis(state.config.interval_ms.max(250));
        let mut collector = MetricsCollector::new(state.config.process_limit);
        *state.capabilities.write().expect("capabilities lock") = Some(collector.capabilities());

        while !stop.load(Ordering::Relaxed) {
            let started = Instant::now();
            let frame = collector.sample(interval);

            *state.snapshot.write().expect("snapshot lock") = Some(frame.clone());
            state
                .history
                .write()
                .expect("history lock")
                .push(frame.clone());
            let _ = state.sender.send(frame);

            let elapsed = started.elapsed();
            if elapsed < interval {
                thread::sleep(interval - elapsed);
            }
        }
    })
}

async fn shutdown_signal(stop: Arc<AtomicBool>) {
    let _ = tokio::signal::ctrl_c().await;
    stop.store(true, Ordering::Relaxed);
}

async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        ok: true,
        version: env!("CARGO_PKG_VERSION"),
        uptime_seconds: state.started_at.elapsed().as_secs(),
        has_snapshot: state.snapshot.read().expect("snapshot lock").is_some(),
    })
}

async fn capabilities(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Result<Json<Capabilities>, ApiError> {
    ensure_auth(&state, &headers, query.token.as_deref())?;
    let capabilities = state
        .capabilities
        .read()
        .expect("capabilities lock")
        .clone()
        .ok_or_else(|| ApiError::unavailable("capabilities are not ready yet"))?;
    Ok(Json(capabilities))
}

async fn snapshot(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Result<Json<MetricsFrame>, ApiError> {
    ensure_auth(&state, &headers, query.token.as_deref())?;
    let snapshot = state
        .snapshot
        .read()
        .expect("snapshot lock")
        .clone()
        .ok_or_else(|| ApiError::unavailable("metrics snapshot is not ready yet"))?;
    Ok(Json(snapshot))
}

async fn history(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<Vec<MetricsFrame>>, ApiError> {
    ensure_auth(&state, &headers, query.token.as_deref())?;
    let window = query
        .window
        .as_deref()
        .map(parse_window)
        .transpose()?
        .unwrap_or_else(|| Duration::from_secs(state.config.retention_seconds));
    let since = Utc::now()
        - chrono::Duration::from_std(window)
            .map_err(|_| ApiError::bad_request("history window is too large"))?;
    let frames = state
        .history
        .read()
        .expect("history lock")
        .frames_since(since);
    Ok(Json(frames))
}

async fn stream(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StreamQuery>,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    ensure_auth(&state, &headers, query.token.as_deref())?;
    let min_interval = Duration::from_millis(
        query
            .interval_ms
            .unwrap_or(state.config.interval_ms)
            .max(250),
    );
    Ok(ws.on_upgrade(move |socket| stream_socket(socket, state, min_interval)))
}

async fn stream_socket(mut socket: WebSocket, state: AppState, min_interval: Duration) {
    let initial_snapshot = { state.snapshot.read().expect("snapshot lock").clone() };
    if let Some(snapshot) = initial_snapshot
        && send_frame(&mut socket, &snapshot).await.is_err()
    {
        return;
    }

    let mut receiver = state.sender.subscribe();
    let mut last_sent = Instant::now()
        .checked_sub(min_interval)
        .unwrap_or_else(Instant::now);

    loop {
        tokio::select! {
            frame = receiver.recv() => {
                let Ok(frame) = frame else {
                    break;
                };
                if last_sent.elapsed() < min_interval {
                    continue;
                }
                if send_frame(&mut socket, &frame).await.is_err() {
                    break;
                }
                last_sent = Instant::now();
            }
            message = socket.recv() => {
                match message {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
}

async fn send_frame(socket: &mut WebSocket, frame: &MetricsFrame) -> Result<(), axum::Error> {
    let payload = serde_json::to_string(frame).unwrap_or_else(|_| "{}".to_string());
    socket.send(Message::Text(payload.into())).await
}

async fn prometheus(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Result<Response, ApiError> {
    ensure_auth(&state, &headers, query.token.as_deref())?;
    if !state.config.enable_prometheus {
        return Err(ApiError::not_found("Prometheus metrics are disabled"));
    }

    let snapshot = state
        .snapshot
        .read()
        .expect("snapshot lock")
        .clone()
        .ok_or_else(|| ApiError::unavailable("metrics snapshot is not ready yet"))?;
    let body = render_prometheus(&snapshot);
    Ok((
        StatusCode::OK,
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        body,
    )
        .into_response())
}

async fn index() -> Response {
    static_response("index.html")
}

async fn static_asset(Path(path): Path<String>) -> Response {
    let clean = path.trim_start_matches('/');
    if STATIC_DIR.get_file(clean).is_some() {
        static_response(clean)
    } else if clean.contains('.') {
        ApiError::not_found("static asset not found").into_response()
    } else {
        static_response("index.html")
    }
}

fn static_response(path: &str) -> Response {
    let Some(file) = STATIC_DIR.get_file(path) else {
        return ApiError::not_found("static asset not found").into_response();
    };

    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let mut response = Response::new(Body::from(file.contents().to_vec()));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(mime.as_ref())
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    response
}

fn render_prometheus(frame: &MetricsFrame) -> String {
    let mut out = String::new();
    out.push_str("# HELP miracle_cpu_usage_percent CPU usage percent.\n");
    out.push_str("# TYPE miracle_cpu_usage_percent gauge\n");
    out.push_str(&format!(
        "miracle_cpu_usage_percent {}\n",
        frame.cpu.global_usage_percent
    ));
    out.push_str("# HELP miracle_memory_usage_percent Memory usage percent.\n");
    out.push_str("# TYPE miracle_memory_usage_percent gauge\n");
    out.push_str(&format!(
        "miracle_memory_usage_percent {}\n",
        frame.memory.usage_percent
    ));
    if let Some(power) = &frame.power {
        out.push_str("# HELP miracle_battery_percent Battery charge percent.\n");
        out.push_str("# TYPE miracle_battery_percent gauge\n");
        out.push_str(&format!(
            "miracle_battery_percent {}\n",
            power.battery_percent
        ));
        if let Some(watts) = power.power_watts {
            out.push_str("# HELP miracle_battery_power_watts Battery charge or discharge power.\n");
            out.push_str("# TYPE miracle_battery_power_watts gauge\n");
            out.push_str(&format!("miracle_battery_power_watts {}\n", watts));
        }
    }
    out.push_str("# HELP miracle_gpu_usage_percent GPU usage percent.\n");
    out.push_str("# TYPE miracle_gpu_usage_percent gauge\n");
    for gpu in &frame.gpus {
        if let Some(value) = gpu.utilization_percent {
            out.push_str(&format!(
                "miracle_gpu_usage_percent{{id=\"{}\",vendor=\"{}\",source=\"{}\"}} {}\n",
                escape_label(&gpu.id),
                escape_label(&gpu.vendor),
                escape_label(&gpu.source),
                value
            ));
        }
    }
    out.push_str("# HELP miracle_disk_usage_percent Disk usage percent.\n");
    out.push_str("# TYPE miracle_disk_usage_percent gauge\n");
    for disk in &frame.disks {
        out.push_str(&format!(
            "miracle_disk_usage_percent{{mount=\"{}\"}} {}\n",
            escape_label(&disk.mount_point),
            disk.usage_percent
        ));
    }
    out.push_str("# HELP miracle_network_receive_bytes_per_second Network receive throughput.\n");
    out.push_str("# TYPE miracle_network_receive_bytes_per_second gauge\n");
    out.push_str("# HELP miracle_network_transmit_bytes_per_second Network transmit throughput.\n");
    out.push_str("# TYPE miracle_network_transmit_bytes_per_second gauge\n");
    for network in &frame.networks {
        out.push_str(&format!(
            "miracle_network_receive_bytes_per_second{{interface=\"{}\"}} {}\n",
            escape_label(&network.name),
            network.received_bytes_per_sec
        ));
        out.push_str(&format!(
            "miracle_network_transmit_bytes_per_second{{interface=\"{}\"}} {}\n",
            escape_label(&network.name),
            network.transmitted_bytes_per_sec
        ));
    }
    out
}

fn escape_label(value: &str) -> String {
    value
        .replace('\\', r"\\")
        .replace('\n', r"\n")
        .replace('"', r#"\""#)
}

fn ensure_auth(
    state: &AppState,
    headers: &HeaderMap,
    query_token: Option<&str>,
) -> Result<(), ApiError> {
    let Some(expected) = &state.config.auth_token else {
        return Ok(());
    };

    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    let custom = headers
        .get("x-miracle-token")
        .and_then(|value| value.to_str().ok());

    if bearer == Some(expected.as_str())
        || custom == Some(expected.as_str())
        || query_token == Some(expected.as_str())
    {
        Ok(())
    } else {
        Err(ApiError::unauthorized("invalid or missing auth token"))
    }
}

fn parse_window(input: &str) -> Result<Duration, ApiError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(ApiError::bad_request("history window cannot be empty"));
    }

    let (number, multiplier) = match input.chars().last().unwrap_or_default() {
        's' | 'S' => (&input[..input.len() - 1], 1),
        'm' | 'M' => (&input[..input.len() - 1], 60),
        'h' | 'H' => (&input[..input.len() - 1], 60 * 60),
        _ => (input, 1),
    };
    let value = number.parse::<u64>().map_err(|_| {
        ApiError::bad_request("history window must be a number followed by s, m, or h")
    })?;
    Ok(Duration::from_secs(value.saturating_mul(multiplier)))
}

fn load_config(cli: Cli) -> Result<AppConfig> {
    let mut config = AppConfig::default();

    if let Some(path) = cli
        .config
        .clone()
        .or_else(|| default_config_path().filter(|path| path.exists()))
    {
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("read config {}", path.display()))?;
        merge_partial(
            &mut config,
            toml::from_str(&text).context("parse TOML config")?,
        )?;
    }

    merge_partial(&mut config, env_config()?)?;
    merge_partial(
        &mut config,
        PartialConfig {
            bind: cli.bind,
            interval_ms: cli.interval_ms,
            retention_seconds: cli.retention_seconds,
            auth_token: cli.auth_token,
            process_limit: cli.process_limit,
            enable_prometheus: cli.enable_prometheus,
        },
    )?;

    if config.interval_ms < 250 {
        return Err(anyhow!("interval_ms must be at least 250"));
    }
    if config.retention_seconds < 10 {
        return Err(anyhow!("retention_seconds must be at least 10"));
    }
    if config.process_limit == 0 {
        return Err(anyhow!("process_limit must be greater than 0"));
    }

    Ok(config)
}

fn default_config_path() -> Option<PathBuf> {
    std::env::current_dir()
        .ok()
        .map(|cwd| cwd.join("miracle-dashboard.toml"))
}

fn env_config() -> Result<PartialConfig> {
    Ok(PartialConfig {
        bind: std::env::var("MIRACLE_BIND").ok(),
        interval_ms: parse_env("MIRACLE_INTERVAL_MS")?,
        retention_seconds: parse_env("MIRACLE_RETENTION_SECONDS")?,
        auth_token: std::env::var("MIRACLE_AUTH_TOKEN").ok(),
        process_limit: parse_env("MIRACLE_PROCESS_LIMIT")?,
        enable_prometheus: parse_env("MIRACLE_ENABLE_PROMETHEUS")?,
    })
}

fn parse_env<T>(key: &str) -> Result<Option<T>>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    std::env::var(key)
        .ok()
        .map(|value| value.parse::<T>().with_context(|| format!("parse {key}")))
        .transpose()
}

fn merge_partial(config: &mut AppConfig, partial: PartialConfig) -> Result<()> {
    if let Some(bind) = partial.bind {
        config.bind = bind
            .parse()
            .with_context(|| format!("parse bind address {bind}"))?;
    }
    if let Some(interval_ms) = partial.interval_ms {
        config.interval_ms = interval_ms;
    }
    if let Some(retention_seconds) = partial.retention_seconds {
        config.retention_seconds = retention_seconds;
    }
    if let Some(auth_token) = partial.auth_token {
        config.auth_token = if auth_token.is_empty() {
            None
        } else {
            Some(auth_token)
        };
    }
    if let Some(process_limit) = partial.process_limit {
        config.process_limit = process_limit;
    }
    if let Some(enable_prometheus) = partial.enable_prometheus {
        config.enable_prometheus = enable_prometheus;
    }
    Ok(())
}

fn is_public_bind(bind: &SocketAddr) -> bool {
    !bind.ip().is_loopback()
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    fn unauthorized(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: message.into(),
        }
    }

    fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    fn unavailable(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ErrorBody {
                error: self.message,
            }),
        )
            .into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_history_windows() {
        assert_eq!(parse_window("15m").unwrap(), Duration::from_secs(900));
        assert_eq!(parse_window("2h").unwrap(), Duration::from_secs(7200));
        assert_eq!(parse_window("30").unwrap(), Duration::from_secs(30));
    }

    #[test]
    fn config_merge_uses_last_writer_wins() {
        let mut config = AppConfig::default();
        merge_partial(
            &mut config,
            PartialConfig {
                bind: Some("127.0.0.1:1".to_string()),
                interval_ms: Some(1000),
                retention_seconds: None,
                auth_token: None,
                process_limit: None,
                enable_prometheus: None,
            },
        )
        .unwrap();
        merge_partial(
            &mut config,
            PartialConfig {
                bind: Some("127.0.0.1:2".to_string()),
                interval_ms: Some(2000),
                retention_seconds: None,
                auth_token: Some("secret".to_string()),
                process_limit: None,
                enable_prometheus: Some(true),
            },
        )
        .unwrap();

        assert_eq!(config.bind, "127.0.0.1:2".parse().unwrap());
        assert_eq!(config.interval_ms, 2000);
        assert_eq!(config.auth_token.as_deref(), Some("secret"));
        assert!(config.enable_prometheus);
    }
}
