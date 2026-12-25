//! 网络网关（M6-8F，`docs/plugins.md` §3「network」）。
//!
//! 单一 HTTPS 网关：只放行 manifest `networkAllow` 里的**精确主机名**；仅 https 与 443、
//! 仅 HTTP/1.1；不读环境代理、无压缩、无 cookie jar；DNS 由网关解析一次并校验**全部**
//! 返回地址，通过后把已校验地址**钉住**给连接（阻断 DNS rebinding）；重定向由网关跟随
//! 并**逐跳复检**。上限数值即契约（见本模块常量）。
//!
//! 本模块**不做准入**：能力集合与域名白名单由宿主在 `plugin::admit` 之后以
//! [`NetContext`] 传入，插件与请求参数都不能伪造。网络客户端依赖只允许出现在本 crate
//! （ADR-0059 / ADR-0062；R5 manifest 扫描对本 crate 开具名豁免）。

use std::collections::HashMap;
use std::net::{Ipv6Addr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use url::{Host, Url};

use crate::bridge::HostCallError;

/// 传输与钉住所需的地址类型（宿主侧构造 `PreparedRequest` / 测试解析器时用；
/// 宿主源码不得直接写 `std::net`——R5 的 src-tauri 符号扫描禁该字面量）。
pub use std::net::{IpAddr, Ipv4Addr, SocketAddr};

// ── 契约上限（plugins.md §3 network；数值即契约，插件可观测）─────────────────

/// URL 原始长度上限。
pub const MAX_URL_BYTES: usize = 2048;
/// 请求体上限。
pub const MAX_REQUEST_BODY_BYTES: usize = 1024 * 1024;
/// 响应体上限（超限即 `NETWORK_TOO_LARGE`，不返回半截）。
pub const MAX_RESPONSE_BODY_BYTES: usize = 8 * 1024 * 1024;
/// 请求头个数上限。
pub const MAX_REQUEST_HEADERS: usize = 32;
/// 单个请求头值上限。
pub const MAX_REQUEST_HEADER_VALUE_BYTES: usize = 8 * 1024;
/// 请求头总字节上限。
pub const MAX_REQUEST_HEADER_TOTAL_BYTES: usize = 32 * 1024;
/// 响应头个数上限。
pub const MAX_RESPONSE_HEADERS: usize = 64;
/// 响应头总字节上限。
pub const MAX_RESPONSE_HEADER_TOTAL_BYTES: usize = 64 * 1024;
/// 连接超时。
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// 单次调用的总超时（且不超过宿主给该调用的期限）。
pub const TOTAL_TIMEOUT: Duration = Duration::from_secs(15);
/// 重定向跳数上限。
pub const MAX_REDIRECTS: usize = 5;
/// 每插件并发上限。
pub const MAX_CONCURRENCY_PER_PLUGIN: usize = 4;
/// 令牌桶速率（次 / 分钟）。
pub const RATE_PER_MINUTE: f64 = 60.0;
/// 令牌桶突发容量。
pub const RATE_BURST: f64 = 10.0;
/// 宿主调用期限（`HostApi::timeout_for`）：比网关内部总超时多 5s 余量，让网关先裁决。
pub const HOST_CALL_TIMEOUT: Duration = Duration::from_secs(20);

/// 网关方法名（与 `docs/plugins.md` §3 方法表逐字一致，大小写敏感）。
pub const METHODS: &[&str] = &["net.fetch"];

/// 是否是网络网关方法（宿主分派用）。
pub fn is_method(method: &str) -> bool {
    METHODS.contains(&method)
}

/// 该方法的宿主调用期限。
pub fn timeout_for(method: &str) -> Option<Duration> {
    is_method(method).then_some(HOST_CALL_TIMEOUT)
}

const ALLOWED_METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"];
const DENIED_REQUEST_HEADERS: &[&str] = &[
    "host",
    "content-length",
    "transfer-encoding",
    "connection",
    "upgrade",
    "te",
    "trailer",
    "proxy-authorization",
    "proxy-connection",
];

// ── 拒绝原因（`NETWORK_DENIED` 的 `details.reason`）──────────────────────────

/// 策略拒绝原因（词表固定，见 plugins.md §3「网关错误码」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DenyReason {
    HostNotAllowed,
    SchemeNotHttps,
    PortNotAllowed,
    AddressBlocked,
    RedirectDenied,
    TooManyRedirects,
    InvalidUrl,
}

impl DenyReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HostNotAllowed => "host_not_allowed",
            Self::SchemeNotHttps => "scheme_not_https",
            Self::PortNotAllowed => "port_not_allowed",
            Self::AddressBlocked => "address_blocked",
            Self::RedirectDenied => "redirect_denied",
            Self::TooManyRedirects => "too_many_redirects",
            Self::InvalidUrl => "invalid_url",
        }
    }
}

// ── 纯策略（无 IO，全部可单测）──────────────────────────────────────────────

/// 主机名归一化：小写 + 去掉末尾 `.`（白名单与请求共用同一口径）。
pub fn normalize_host(host: &str) -> String {
    host.to_ascii_lowercase().trim_end_matches('.').to_string()
}

/// 归一化后的主机名是否在白名单里（**精确相等**，不支持子域通配）。
pub fn host_allowed(host: &str, allow: &[String]) -> bool {
    let normalized = normalize_host(host);
    !normalized.is_empty() && allow.iter().any(|a| normalize_host(a) == normalized)
}

/// 解析并校验一次请求 URL：仅 https、仅 443、无 userinfo、长度受限、无控制字符；
/// host 必须是域名（IP 字面量一律拒）。返回 `Url` 与归一化主机名。
pub fn validate_url(raw: &str) -> Result<(Url, String), DenyReason> {
    if raw.len() > MAX_URL_BYTES || raw.chars().any(char::is_control) {
        return Err(DenyReason::InvalidUrl);
    }
    let url = Url::parse(raw).map_err(|_| DenyReason::InvalidUrl)?;
    if url.scheme() != "https" {
        return Err(DenyReason::SchemeNotHttps);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(DenyReason::InvalidUrl);
    }
    if url.port_or_known_default() != Some(443) {
        return Err(DenyReason::PortNotAllowed);
    }
    let host = match url.host() {
        Some(Host::Domain(domain)) => normalize_host(domain),
        // IP 字面量永远不在白名单里（白名单只收精确域名）。
        Some(Host::Ipv4(_)) | Some(Host::Ipv6(_)) => return Err(DenyReason::HostNotAllowed),
        None => return Err(DenyReason::InvalidUrl),
    };
    if host.is_empty() {
        return Err(DenyReason::InvalidUrl);
    }
    Ok((url, host))
}

/// 地址策略：返回 `true` 表示该地址**必须拒绝**（plugins.md §3 network 的清单）。
pub fn address_blocked(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4_blocked(v4),
        IpAddr::V6(v6) => {
            if v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() {
                return true;
            }
            let segments = v6.segments();
            // fc00::/7（ULA）
            if segments[0] & 0xfe00 == 0xfc00 {
                return true;
            }
            // fe80::/10（link-local，含 metadata 走 IPv6 的情形）
            if segments[0] & 0xffc0 == 0xfe80 {
                return true;
            }
            // 2001:db8::/32（文档段）
            if segments[0] == 0x2001 && segments[1] == 0x0db8 {
                return true;
            }
            // 映射 / 兼容 / 6to4 / NAT64 / Teredo：按内嵌 IPv4 判定。
            match embedded_v4(&v6) {
                Some(v4) => v4_blocked(v4),
                None => false,
            }
        }
    }
}

fn v4_blocked(v4: Ipv4Addr) -> bool {
    let o = v4.octets();
    // 0.0.0.0/8、127/8、10/8、172.16/12、192.168/16、169.254/16（含 169.254.169.254）
    if o[0] == 0 || o[0] == 127 || o[0] == 10 {
        return true;
    }
    if o[0] == 172 && (16..=31).contains(&o[1]) {
        return true;
    }
    if o[0] == 192 && o[1] == 168 {
        return true;
    }
    if o[0] == 169 && o[1] == 254 {
        return true;
    }
    // 100.64/10（CGNAT）
    if o[0] == 100 && (64..=127).contains(&o[1]) {
        return true;
    }
    // 192.0.0/24、192.0.2/24、198.18/15、198.51.100/24、203.0.113/24
    if o[0] == 192 && o[1] == 0 && (o[2] == 0 || o[2] == 2) {
        return true;
    }
    if o[0] == 198 && (o[1] == 18 || o[1] == 19) {
        return true;
    }
    if o[0] == 198 && o[1] == 51 && o[2] == 100 {
        return true;
    }
    if o[0] == 203 && o[1] == 0 && o[2] == 113 {
        return true;
    }
    // 224/4（组播）+ 240/4（保留）+ 255.255.255.255（广播）
    o[0] >= 224
}

/// IPv4-mapped / IPv4-compatible / 6to4 / NAT64 / Teredo 内嵌的 IPv4。
fn embedded_v4(v6: &Ipv6Addr) -> Option<Ipv4Addr> {
    let s = v6.segments();
    let low32 = Ipv4Addr::new(
        (s[6] >> 8) as u8,
        (s[6] & 0xff) as u8,
        (s[7] >> 8) as u8,
        (s[7] & 0xff) as u8,
    );
    // ::ffff:0:0/96
    if s[0] == 0 && s[1] == 0 && s[2] == 0 && s[3] == 0 && s[4] == 0 && s[5] == 0xffff {
        return Some(low32);
    }
    // ::/96（含 :: 与 ::1，已在上面被 loopback / unspecified 拦掉）
    if s[0..6].iter().all(|seg| *seg == 0) {
        return Some(low32);
    }
    // 2002::/16（6to4）
    if s[0] == 0x2002 {
        return Some(Ipv4Addr::new(
            (s[1] >> 8) as u8,
            (s[1] & 0xff) as u8,
            (s[2] >> 8) as u8,
            (s[2] & 0xff) as u8,
        ));
    }
    // 64:ff9b::/96（NAT64）
    if s[0] == 0x0064 && s[1] == 0xff9b && s[2] == 0 && s[3] == 0 && s[4] == 0 && s[5] == 0 {
        return Some(low32);
    }
    // 2001::/32（Teredo）：末 32 位取反
    if s[0] == 0x2001 && s[1] == 0x0000 {
        let raw = u32::from(low32) ^ 0xffff_ffff;
        return Some(Ipv4Addr::from(raw));
    }
    None
}

/// 方法是否在固定集合内（大小写敏感）。
pub fn method_allowed(method: &str) -> bool {
    ALLOWED_METHODS.contains(&method)
}

/// 请求头名是否是合法 HTTP token（防注入与畸形头）。
pub fn header_name_valid(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(
                    b,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

/// 请求头名是否被禁（denylist + 任何 `proxy-*`）。
pub fn header_name_denied(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("proxy-") || DENIED_REQUEST_HEADERS.contains(&lower.as_str())
}

/// 是否是带 `Location` 语义的重定向状态码。
fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

// ── 传输抽象（真实实现 = reqwest；测试 = 进程内 stub）────────────────────────

/// 一次调用的取消与期限（网关与传输共用）。
#[derive(Debug, Clone)]
pub struct CallControl {
    /// 撤权 / 禁用 / 停用时由宿主置位。
    pub cancel: Arc<AtomicBool>,
    /// 本次调用的绝对期限。
    pub deadline: Instant,
}

/// 已通过全部策略校验、地址已钉住的单跳请求。
#[derive(Debug, Clone)]
pub struct PreparedRequest {
    pub method: String,
    pub url: String,
    /// 归一化主机名（SNI / `Host` 用它，连接走 `pinned`）。
    pub host: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    /// 已通过地址策略的解析结果：连接**只**走这些地址。
    pub pinned: Vec<SocketAddr>,
    pub control: CallControl,
}

/// 响应汇停止原因（由网关侧 sink 判定）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinkStop {
    TooLarge,
    Cancelled,
    Timeout,
}

/// 传输层错误。
#[derive(Debug)]
pub enum TransportError {
    /// 网关侧 sink 要求中止（上限 / 取消 / 期限）。
    Stopped(SinkStop),
    Timeout,
    Cancelled,
    /// DNS / TLS / 连接 / 读失败。
    Network(String),
}

/// 响应接收端：传输层把状态行、响应头与分块喂进来，上限 / 取消 / 期限由网关侧判定。
pub trait ResponseSink {
    fn on_headers(&mut self, status: u16, headers: &[(String, String)]) -> Result<(), SinkStop>;
    fn on_chunk(&mut self, chunk: &[u8]) -> Result<(), SinkStop>;
}

/// 解析器抽象（真实 = 系统解析；测试 = 脚本化答案）。
pub trait Resolver: Send + Sync + 'static {
    fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, String>;
}

/// 单跳传输（**不**跟随重定向；重定向由网关逐跳复检）。
pub trait Transport: Send + Sync + 'static {
    fn send(
        &self,
        req: &PreparedRequest,
        sink: &mut dyn ResponseSink,
    ) -> Result<(), TransportError>;
}

/// 系统解析器：`ToSocketAddrs`（在网关线程上同步执行）。
pub struct SystemResolver;

impl Resolver for SystemResolver {
    fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, String> {
        let addrs = (host, 443u16)
            .to_socket_addrs()
            .map_err(|e| e.to_string())?;
        let mut out: Vec<IpAddr> = Vec::new();
        for addr in addrs {
            if !out.contains(&addr.ip()) {
                out.push(addr.ip());
            }
        }
        Ok(out)
    }
}

/// 真实传输：reqwest（rustls + OS 信任库）+ current_thread 运行时。
pub struct ReqwestTransport {
    runtime: OnceLock<tokio::runtime::Runtime>,
}

impl ReqwestTransport {
    pub fn new() -> Self {
        Self {
            runtime: OnceLock::new(),
        }
    }

    fn runtime(&self) -> Result<&tokio::runtime::Runtime, TransportError> {
        if let Some(rt) = self.runtime.get() {
            return Ok(rt);
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| TransportError::Network(format!("无法启动网络运行时：{e}")))?;
        let _ = self.runtime.set(rt);
        self.runtime
            .get()
            .ok_or_else(|| TransportError::Network("网络运行时初始化失败".to_string()))
    }
}

impl Default for ReqwestTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport for ReqwestTransport {
    fn send(
        &self,
        req: &PreparedRequest,
        sink: &mut dyn ResponseSink,
    ) -> Result<(), TransportError> {
        let client = build_client(req)?;
        let method = reqwest::Method::from_bytes(req.method.as_bytes())
            .map_err(|e| TransportError::Network(format!("方法非法：{e}")))?;
        let mut builder = client.request(method, &req.url);
        for (name, value) in &req.headers {
            builder = builder.header(name, value);
        }
        if let Some(body) = &req.body {
            builder = builder.body(body.clone());
        }
        let control = req.control.clone();
        let remaining = control.deadline.saturating_duration_since(Instant::now());
        let runtime = self.runtime()?;
        runtime.block_on(async move {
            let request = async {
                let mut response = builder.send().await.map_err(map_reqwest_error)?;
                let status = response.status().as_u16();
                let headers: Vec<(String, String)> = response
                    .headers()
                    .iter()
                    .map(|(name, value)| {
                        (
                            name.as_str().to_string(),
                            String::from_utf8_lossy(value.as_bytes()).to_string(),
                        )
                    })
                    .collect();
                sink.on_headers(status, &headers)
                    .map_err(TransportError::Stopped)?;
                while let Some(chunk) = response.chunk().await.map_err(map_reqwest_error)? {
                    sink.on_chunk(&chunk).map_err(TransportError::Stopped)?;
                }
                Ok::<(), TransportError>(())
            };
            tokio::select! {
                biased;
                _ = wait_cancel(control.cancel.clone()) => Err(TransportError::Cancelled),
                result = tokio::time::timeout(remaining, request) => match result {
                    Ok(inner) => inner,
                    Err(_) => Err(TransportError::Timeout),
                },
            }
        })
    }
}

async fn wait_cancel(flag: Arc<AtomicBool>) {
    while !flag.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn build_client(req: &PreparedRequest) -> Result<reqwest::Client, TransportError> {
    let remaining = req
        .control
        .deadline
        .saturating_duration_since(Instant::now());
    let total = remaining.min(TOTAL_TIMEOUT);
    reqwest::Client::builder()
        // 重定向由网关逐跳复检：传输层绝不自动跟随。
        .redirect(reqwest::redirect::Policy::none())
        // 不走代理（也不读环境变量）。
        .no_proxy()
        .connect_timeout(CONNECT_TIMEOUT.min(total))
        .timeout(total)
        // 连接只走已通过地址策略的地址（阻断 DNS rebinding）。
        .resolve_to_addrs(&req.host, &req.pinned)
        .build()
        .map_err(|e| TransportError::Network(format!("无法构造 HTTPS 客户端：{e}")))
}

fn map_reqwest_error(err: reqwest::Error) -> TransportError {
    if err.is_timeout() {
        TransportError::Timeout
    } else {
        TransportError::Network(err.to_string())
    }
}

// ── 网关 ───────────────────────────────────────────────────────────────────

/// 宿主在 `plugin::admit` 之后构造的调用上下文：能力与白名单都不可由插件伪造。
#[derive(Debug, Clone)]
pub struct NetContext {
    pub plugin_id: String,
    /// manifest `networkAllow`（已由内核校验并去重）。
    pub allowed_hosts: Vec<String>,
    /// 宿主给本次调用的期限（`HostApi::timeout_for` 或默认 `call_timeout`）。
    pub deadline: Duration,
}

/// 网络网关：策略 + 限流 + 在途登记 + 逐跳复检。
pub struct NetGateway {
    transport: Arc<dyn Transport>,
    resolver: Arc<dyn Resolver>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    plugins: HashMap<String, PluginState>,
}

struct PluginState {
    inflight: usize,
    tokens: f64,
    last_refill: Instant,
    cancels: Vec<Arc<AtomicBool>>,
}

impl Default for NetGateway {
    fn default() -> Self {
        Self::new()
    }
}

impl NetGateway {
    /// 生产构造：reqwest + 系统解析（构造期零 IO）。
    pub fn new() -> Self {
        Self::with_parts(Arc::new(ReqwestTransport::new()), Arc::new(SystemResolver))
    }

    /// 注入传输与解析器（测试用；策略与限流仍在网关侧）。
    pub fn with_parts(transport: Arc<dyn Transport>, resolver: Arc<dyn Resolver>) -> Self {
        Self {
            transport,
            resolver,
            state: Mutex::new(State::default()),
        }
    }

    /// 取消该插件全部在途请求（撤权 / 禁用 / 停用）。
    pub fn cancel_plugin(&self, plugin_id: &str) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = state.plugins.get_mut(plugin_id) {
            for flag in entry.cancels.drain(..) {
                flag.store(true, Ordering::SeqCst);
            }
        }
    }

    /// 执行一次网关调用。
    pub fn call(
        &self,
        ctx: &NetContext,
        method: &str,
        params: &Value,
    ) -> Result<Value, HostCallError> {
        if !is_method(method) {
            return Err(HostCallError::new(
                "INVALID_COMMAND",
                format!("未知网关方法：{method}"),
            ));
        }
        let params = parse_params(params)?;
        let permit = self.acquire(&ctx.plugin_id)?;
        let control = CallControl {
            cancel: permit.cancel.clone(),
            deadline: Instant::now() + ctx.deadline.min(TOTAL_TIMEOUT),
        };

        let mut url_raw = params.url;
        let mut method_name = params.method;
        let mut body = params.body;
        let headers = params.headers;
        let mut hops = 0usize;
        loop {
            if control.cancel.load(Ordering::SeqCst) {
                return Err(cancelled());
            }
            if Instant::now() >= control.deadline {
                return Err(timeout());
            }
            // 每一跳都重做 scheme / 端口 / userinfo / 白名单 / DNS + 地址策略。
            let (url, host) = validate_url(&url_raw).map_err(|reason| {
                audit(&ctx.plugin_id, &url_raw, reason);
                denied(reason, &url_raw)
            })?;
            if !host_allowed(&host, &ctx.allowed_hosts) {
                audit(&ctx.plugin_id, &host, DenyReason::HostNotAllowed);
                return Err(denied(DenyReason::HostNotAllowed, &host));
            }
            let addrs = self
                .resolver
                .resolve(&host)
                .map_err(|e| network_error(format!("DNS 解析失败（{host}）：{e}")))?;
            if addrs.is_empty() {
                return Err(network_error(format!("DNS 无结果（{host}）")));
            }
            for ip in &addrs {
                if address_blocked(*ip) {
                    audit(&ctx.plugin_id, &host, DenyReason::AddressBlocked);
                    return Err(denied(DenyReason::AddressBlocked, &host));
                }
            }
            let pinned: Vec<SocketAddr> =
                addrs.iter().map(|ip| SocketAddr::new(*ip, 443)).collect();
            let prepared = PreparedRequest {
                method: method_name.clone(),
                url: url.to_string(),
                host: host.clone(),
                headers: headers.clone(),
                body: body.clone(),
                pinned,
                control: control.clone(),
            };
            let mut sink = LimitSink::new(control.clone());
            match self.transport.send(&prepared, &mut sink) {
                Ok(()) => {}
                Err(TransportError::Stopped(stop)) => return Err(map_stop(stop)),
                Err(TransportError::Timeout) => return Err(timeout()),
                Err(TransportError::Cancelled) => return Err(cancelled()),
                Err(TransportError::Network(detail)) => return Err(network_error(detail)),
            }

            // 带 `Location` 的 3xx：逐跳复检后跟随；无 `Location` 的 3xx 原样返回。
            if is_redirect(sink.status)
                && let Some(location) = sink.header("location")
            {
                if hops >= MAX_REDIRECTS {
                    audit(&ctx.plugin_id, &host, DenyReason::TooManyRedirects);
                    return Err(denied(DenyReason::TooManyRedirects, &host));
                }
                let next = url.join(&location).map_err(|_| {
                    audit(&ctx.plugin_id, &host, DenyReason::RedirectDenied);
                    denied(DenyReason::RedirectDenied, &host)
                })?;
                hops += 1;
                // 301 / 302 / 303 按 HTTP 语义转为 GET 并丢弃请求体；307 / 308 保留。
                if matches!(sink.status, 301..=303) {
                    method_name = "GET".to_string();
                    body = None;
                }
                url_raw = next.to_string();
                continue;
            }

            let text = String::from_utf8(sink.body)
                .map_err(|_| HostCallError::new("UNSUPPORTED_ENCODING", "响应体不是 UTF-8"))?;
            let headers: Vec<Value> = sink
                .headers
                .iter()
                .map(|(name, value)| json!({ "name": name, "value": value }))
                .collect();
            return Ok(json!({
                "status": sink.status,
                "headers": headers,
                "body": text,
                "finalUrl": url.to_string(),
                "redirects": hops,
            }));
        }
    }

    fn acquire(&self, plugin_id: &str) -> Result<Permit<'_>, HostCallError> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let entry = state
            .plugins
            .entry(plugin_id.to_string())
            .or_insert_with(|| PluginState {
                inflight: 0,
                tokens: RATE_BURST,
                last_refill: Instant::now(),
                cancels: Vec::new(),
            });
        let now = Instant::now();
        let elapsed = now.duration_since(entry.last_refill).as_secs_f64();
        entry.tokens = (entry.tokens + elapsed * (RATE_PER_MINUTE / 60.0)).min(RATE_BURST);
        entry.last_refill = now;
        if entry.inflight >= MAX_CONCURRENCY_PER_PLUGIN || entry.tokens < 1.0 {
            return Err(HostCallError::new(
                "RATE_LIMITED",
                "网络调用已达上限（并发 4 / 60 次每分钟）：稍后重试",
            ));
        }
        entry.tokens -= 1.0;
        entry.inflight += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        entry.cancels.push(cancel.clone());
        Ok(Permit {
            gateway: self,
            plugin_id: plugin_id.to_string(),
            cancel,
        })
    }
}

/// 在途许可：drop 时归还并发额度并注销取消句柄。
struct Permit<'a> {
    gateway: &'a NetGateway,
    plugin_id: String,
    cancel: Arc<AtomicBool>,
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        let mut state = self.gateway.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = state.plugins.get_mut(&self.plugin_id) {
            entry.inflight = entry.inflight.saturating_sub(1);
            entry
                .cancels
                .retain(|flag| !Arc::ptr_eq(flag, &self.cancel));
        }
    }
}

/// 网关侧响应汇：响应头上限、响应体上限、取消与期限。
struct LimitSink {
    control: CallControl,
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl LimitSink {
    fn new(control: CallControl) -> Self {
        Self {
            control,
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    fn check(&self) -> Result<(), SinkStop> {
        if self.control.cancel.load(Ordering::SeqCst) {
            return Err(SinkStop::Cancelled);
        }
        if Instant::now() >= self.control.deadline {
            return Err(SinkStop::Timeout);
        }
        Ok(())
    }

    fn header(&self, name: &str) -> Option<String> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    }
}

impl ResponseSink for LimitSink {
    fn on_headers(&mut self, status: u16, headers: &[(String, String)]) -> Result<(), SinkStop> {
        self.check()?;
        if headers.len() > MAX_RESPONSE_HEADERS {
            return Err(SinkStop::TooLarge);
        }
        let mut total = 0usize;
        for (name, value) in headers {
            total += name.len() + value.len();
            if total > MAX_RESPONSE_HEADER_TOTAL_BYTES {
                return Err(SinkStop::TooLarge);
            }
        }
        // 声明的 `Content-Length` 超限即早拒（不必读完）。
        if let Some((_, declared)) = headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
            && declared
                .trim()
                .parse::<u64>()
                .is_ok_and(|len| len > MAX_RESPONSE_BODY_BYTES as u64)
        {
            return Err(SinkStop::TooLarge);
        }
        self.status = status;
        self.headers = headers.to_vec();
        Ok(())
    }

    fn on_chunk(&mut self, chunk: &[u8]) -> Result<(), SinkStop> {
        self.check()?;
        if self.body.len() + chunk.len() > MAX_RESPONSE_BODY_BYTES {
            return Err(SinkStop::TooLarge);
        }
        self.body.extend_from_slice(chunk);
        Ok(())
    }
}

// ── 参数解析 ───────────────────────────────────────────────────────────────

struct RequestParams {
    url: String,
    method: String,
    headers: Vec<(String, String)>,
    body: Option<Vec<u8>>,
}

fn parse_params(params: &Value) -> Result<RequestParams, HostCallError> {
    let url = params
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_params("url 必须是字符串"))?
        .to_string();
    let method = match params.get("method") {
        None | Some(Value::Null) => "GET".to_string(),
        Some(value) => value
            .as_str()
            .ok_or_else(|| invalid_params("method 必须是字符串"))?
            .to_string(),
    };
    if !method_allowed(&method) {
        return Err(invalid_params(format!("方法不在固定集合内：{method}")));
    }
    let headers = match params.get("headers") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let name = item
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid_params("headers[].name 必须是字符串"))?;
                let value = item
                    .get("value")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid_params("headers[].value 必须是字符串"))?;
                out.push((name.to_string(), value.to_string()));
            }
            out
        }
        Some(_) => return Err(invalid_params("headers 必须是 [{name, value}] 数组")),
    };
    if headers.len() > MAX_REQUEST_HEADERS {
        return Err(too_large("请求头个数超过上限"));
    }
    let mut total = 0usize;
    for (name, value) in &headers {
        if !header_name_valid(name) {
            return Err(invalid_params(format!("请求头名非法：{name}")));
        }
        if header_name_denied(name) {
            return Err(invalid_params(format!("请求头被禁：{name}")));
        }
        if value.contains(['\r', '\n']) {
            return Err(invalid_params(format!("请求头值不得含换行：{name}")));
        }
        if value.len() > MAX_REQUEST_HEADER_VALUE_BYTES {
            return Err(too_large(format!("请求头值超过上限：{name}")));
        }
        total += name.len() + value.len();
        if total > MAX_REQUEST_HEADER_TOTAL_BYTES {
            return Err(too_large("请求头总字节超过上限"));
        }
    }
    let body = match params.get("body") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => {
            if text.len() > MAX_REQUEST_BODY_BYTES {
                return Err(too_large("请求体超过上限"));
            }
            Some(text.as_bytes().to_vec())
        }
        Some(_) => return Err(invalid_params("body 必须是字符串")),
    };
    if body.is_some() && matches!(method.as_str(), "GET" | "HEAD") {
        return Err(invalid_params("GET / HEAD 不得带 body"));
    }
    Ok(RequestParams {
        url,
        method,
        headers,
        body,
    })
}

// ── 错误与审计 ─────────────────────────────────────────────────────────────

fn invalid_params(detail: impl Into<String>) -> HostCallError {
    HostCallError::new("INVALID_PARAMS", detail)
}

fn too_large(detail: impl Into<String>) -> HostCallError {
    HostCallError::new("NETWORK_TOO_LARGE", detail)
}

fn network_error(detail: impl Into<String>) -> HostCallError {
    HostCallError::new("NETWORK_ERROR", detail)
}

fn timeout() -> HostCallError {
    HostCallError::new("NETWORK_TIMEOUT", "网络调用超时")
}

fn cancelled() -> HostCallError {
    HostCallError::new("CANCELLED", "插件已停用或在途调用被取消")
}

fn denied(reason: DenyReason, host: &str) -> HostCallError {
    HostCallError::new(
        "NETWORK_DENIED",
        format!("网络策略拒绝（{}）：{host}", reason.as_str()),
    )
    .with_details(json!({ "reason": reason.as_str(), "host": host }))
}

fn map_stop(stop: SinkStop) -> HostCallError {
    match stop {
        SinkStop::TooLarge => too_large("响应超过上限"),
        SinkStop::Cancelled => cancelled(),
        SinkStop::Timeout => timeout(),
    }
}

/// 审计：只记插件 ID + host + 拒绝原因（绝不记 URL 查询串、请求 / 响应体）。
fn audit(plugin_id: &str, host: &str, reason: DenyReason) {
    tracing::warn!(
        plugin = plugin_id,
        host,
        reason = reason.as_str(),
        "网络网关拒绝"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    const PUBLIC_V4: &str = "93.184.216.34";
    const PUBLIC_V6: &str = "2606:2800:220:1:248:1893:25c8:1946";

    // ── 纯策略 ────────────────────────────────────────────────────────────

    #[test]
    fn url_validation_enforces_https_port_host_and_shape() {
        let ok = validate_url("https://api.example.com/v1?q=1").unwrap();
        assert_eq!(ok.1, "api.example.com");
        // 归一化：小写 + 去末尾点。
        assert_eq!(
            validate_url("https://API.Example.COM./x").unwrap().1,
            "api.example.com"
        );
        // 显式 443 允许。
        assert!(validate_url("https://api.example.com:443/x").is_ok());

        for (raw, want) in [
            ("http://api.example.com/", DenyReason::SchemeNotHttps),
            ("ws://api.example.com/", DenyReason::SchemeNotHttps),
            ("https://api.example.com:8443/", DenyReason::PortNotAllowed),
            ("https://user:pw@api.example.com/", DenyReason::InvalidUrl),
            ("https://user@api.example.com/", DenyReason::InvalidUrl),
            ("https://192.0.2.1/", DenyReason::HostNotAllowed),
            ("https://[2606:2800:220:1::1]/", DenyReason::HostNotAllowed),
            ("not a url", DenyReason::InvalidUrl),
            ("https://api.example.com/\n", DenyReason::InvalidUrl),
        ] {
            assert_eq!(validate_url(raw).unwrap_err(), want, "{raw}");
        }
        let long = format!("https://api.example.com/{}", "a".repeat(MAX_URL_BYTES));
        assert_eq!(validate_url(&long).unwrap_err(), DenyReason::InvalidUrl);
    }

    #[test]
    fn allowlist_is_exact_match_without_wildcards_or_subdomains() {
        let allow = vec!["api.example.com".to_string()];
        assert!(host_allowed("api.example.com", &allow));
        assert!(host_allowed("API.example.com.", &allow));
        assert!(!host_allowed("evil.api.example.com", &allow));
        assert!(!host_allowed("example.com", &allow));
        assert!(!host_allowed("api.example.com.evil.test", &allow));
        assert!(!host_allowed("", &allow));
        assert!(!host_allowed("api.example.com", &[]));
    }

    #[test]
    fn address_policy_blocks_every_reserved_range_and_allows_public() {
        for blocked in [
            "0.0.0.0",
            "0.1.2.3",
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "100.127.255.255",
            "192.0.0.1",
            "192.0.2.1",
            "198.18.0.1",
            "198.19.255.255",
            "198.51.100.1",
            "203.0.113.1",
            "224.0.0.1",
            "240.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "ff02::1",
            "2001:db8::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "::ffff:169.254.169.254",
            "::7f00:1",
            "2002:7f00:0001::",
            "64:ff9b::7f00:1",
            "2001:0000:4136:e378:8000:63bf:3fff:fdd2",
        ] {
            let ip: IpAddr = blocked.parse().unwrap();
            assert!(address_blocked(ip), "{blocked} 应被拒");
        }
        for allowed in [
            PUBLIC_V4,
            "8.8.8.8",
            "172.32.0.1",
            "100.63.255.255",
            PUBLIC_V6,
            "::ffff:93.184.216.34",
            "2002:5db8:d822::",
        ] {
            let ip: IpAddr = allowed.parse().unwrap();
            assert!(!address_blocked(ip), "{allowed} 应放行");
        }
    }

    #[test]
    fn method_and_header_rules() {
        for m in ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"] {
            assert!(method_allowed(m), "{m}");
        }
        for m in ["get", "OPTIONS", "TRACE", "CONNECT", ""] {
            assert!(!method_allowed(m), "{m}");
        }
        assert!(header_name_valid("X-Api-Key") && header_name_valid("accept"));
        assert!(!header_name_valid("bad header") && !header_name_valid(""));
        for denied in [
            "Host",
            "content-length",
            "Transfer-Encoding",
            "connection",
            "Upgrade",
            "TE",
            "trailer",
            "Proxy-Authorization",
            "proxy-connection",
            "PROXY-anything",
        ] {
            assert!(header_name_denied(denied), "{denied}");
        }
        assert!(!header_name_denied("authorization") && !header_name_denied("x-api-key"));
    }

    // ── stub 传输 / 解析器 ───────────────────────────────────────────────

    #[derive(Clone)]
    struct StubResponse {
        status: u16,
        headers: Vec<(String, String)>,
        chunks: Vec<Vec<u8>>,
        /// 喂第一块之前先等这么久（用于期限 / 取消测试）。
        delay: Option<Duration>,
    }

    impl StubResponse {
        fn ok(body: &str) -> Self {
            Self {
                status: 200,
                headers: vec![("content-type".into(), "text/plain".into())],
                chunks: vec![body.as_bytes().to_vec()],
                delay: None,
            }
        }

        fn redirect(location: &str) -> Self {
            Self {
                status: 302,
                headers: vec![("location".into(), location.into())],
                chunks: Vec::new(),
                delay: None,
            }
        }
    }

    struct StubTransport {
        script: StdMutex<Vec<StubResponse>>,
        calls: StdMutex<Vec<PreparedRequest>>,
    }

    impl StubTransport {
        fn new(script: Vec<StubResponse>) -> Arc<Self> {
            Arc::new(Self {
                script: StdMutex::new(script),
                calls: StdMutex::new(Vec::new()),
            })
        }

        fn calls(&self) -> Vec<PreparedRequest> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl Transport for StubTransport {
        fn send(
            &self,
            req: &PreparedRequest,
            sink: &mut dyn ResponseSink,
        ) -> Result<(), TransportError> {
            self.calls.lock().unwrap().push(req.clone());
            let next = {
                let mut script = self.script.lock().unwrap();
                if script.is_empty() {
                    None
                } else {
                    Some(script.remove(0))
                }
            };
            let Some(response) = next else {
                return Err(TransportError::Network("stub 脚本已空".into()));
            };
            if let Some(delay) = response.delay {
                std::thread::sleep(delay);
            }
            sink.on_headers(response.status, &response.headers)
                .map_err(TransportError::Stopped)?;
            for chunk in &response.chunks {
                sink.on_chunk(chunk).map_err(TransportError::Stopped)?;
            }
            Ok(())
        }
    }

    struct StubResolver {
        answers: StdMutex<HashMap<String, Vec<IpAddr>>>,
        default: Vec<IpAddr>,
    }

    impl StubResolver {
        fn new(default: Vec<IpAddr>) -> Arc<Self> {
            Arc::new(Self {
                answers: StdMutex::new(HashMap::new()),
                default,
            })
        }

        fn with(self: &Arc<Self>, host: &str, addrs: Vec<IpAddr>) -> Arc<Self> {
            self.answers.lock().unwrap().insert(host.to_string(), addrs);
            self.clone()
        }
    }

    impl Resolver for StubResolver {
        fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, String> {
            Ok(self
                .answers
                .lock()
                .unwrap()
                .get(host)
                .cloned()
                .unwrap_or_else(|| self.default.clone()))
        }
    }

    fn ctx(hosts: &[&str]) -> NetContext {
        NetContext {
            plugin_id: "com.example.plugin".into(),
            allowed_hosts: hosts.iter().map(|h| h.to_string()).collect(),
            deadline: Duration::from_secs(20),
        }
    }

    fn gateway(transport: Arc<dyn Transport>, resolver: Arc<dyn Resolver>) -> NetGateway {
        NetGateway::with_parts(transport, resolver)
    }

    fn public() -> Vec<IpAddr> {
        vec![PUBLIC_V4.parse().unwrap()]
    }

    fn code_of(err: &HostCallError) -> &str {
        &err.code
    }

    fn reason_of(err: &HostCallError) -> String {
        err.details
            .as_ref()
            .and_then(|d| d.get("reason"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }

    #[test]
    fn happy_path_returns_status_headers_body_and_pins_the_validated_address() {
        let transport = StubTransport::new(vec![StubResponse::ok("hello")]);
        let resolver = StubResolver::new(public());
        let gw = gateway(transport.clone(), resolver);
        let out = gw
            .call(
                &ctx(&["api.example.com"]),
                "net.fetch",
                &json!({ "url": "https://api.example.com/v1", "method": "POST", "headers": [{ "name": "x-api-key", "value": "k" }], "body": "payload" }),
            )
            .unwrap();
        assert_eq!(out["status"], 200);
        assert_eq!(out["body"], "hello");
        assert_eq!(out["finalUrl"], "https://api.example.com/v1");
        assert_eq!(out["redirects"], 0);
        assert_eq!(out["headers"][0]["name"], "content-type");
        let calls = transport.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].host, "api.example.com", "SNI / Host 用原主机名");
        assert_eq!(
            calls[0].pinned,
            vec![SocketAddr::new(PUBLIC_V4.parse().unwrap(), 443)],
            "连接只走已校验地址"
        );
        assert_eq!(calls[0].method, "POST");
        assert_eq!(calls[0].body.as_deref(), Some(&b"payload"[..]));
    }

    #[test]
    fn policy_denials_happen_before_any_request() {
        let transport = StubTransport::new(vec![StubResponse::ok("x")]);
        let resolver = StubResolver::new(public());
        let gw = gateway(transport.clone(), resolver);
        for (url, want_reason) in [
            ("https://evil.test/", "host_not_allowed"),
            ("http://api.example.com/", "scheme_not_https"),
            ("https://api.example.com:8443/", "port_not_allowed"),
            ("https://user@api.example.com/", "invalid_url"),
            ("https://192.0.2.1/", "host_not_allowed"),
        ] {
            let err = gw
                .call(
                    &ctx(&["api.example.com"]),
                    "net.fetch",
                    &json!({ "url": url }),
                )
                .unwrap_err();
            assert_eq!(code_of(&err), "NETWORK_DENIED", "{url}");
            assert_eq!(reason_of(&err), want_reason, "{url}");
        }
        assert!(transport.calls().is_empty(), "被拒的调用不得发出任何请求");
    }

    #[test]
    fn dns_answers_are_validated_in_full_and_rebinding_is_blocked() {
        // 混合答案：只要有一个被禁地址即整体拒绝（fail-closed）。
        let transport = StubTransport::new(vec![StubResponse::ok("x")]);
        let resolver = StubResolver::new(vec![
            PUBLIC_V4.parse().unwrap(),
            "127.0.0.1".parse().unwrap(),
        ]);
        let gw = gateway(transport.clone(), resolver);
        let err = gw
            .call(
                &ctx(&["api.example.com"]),
                "net.fetch",
                &json!({ "url": "https://api.example.com/" }),
            )
            .unwrap_err();
        assert_eq!(code_of(&err), "NETWORK_DENIED");
        assert_eq!(reason_of(&err), "address_blocked");
        assert!(transport.calls().is_empty());

        // 全部私网：同样拒绝。
        let transport = StubTransport::new(vec![StubResponse::ok("x")]);
        let resolver = StubResolver::new(vec!["10.0.0.5".parse().unwrap()]);
        let gw = gateway(transport.clone(), resolver);
        assert_eq!(
            code_of(
                &gw.call(
                    &ctx(&["api.example.com"]),
                    "net.fetch",
                    &json!({ "url": "https://api.example.com/" })
                )
                .unwrap_err()
            ),
            "NETWORK_DENIED"
        );
        assert!(transport.calls().is_empty());

        // 钉住：解析结果只有已校验地址，连接目标即这些地址。
        let transport = StubTransport::new(vec![StubResponse::ok("x")]);
        let resolver =
            StubResolver::new(vec![PUBLIC_V4.parse().unwrap(), PUBLIC_V6.parse().unwrap()]);
        let gw = gateway(transport.clone(), resolver);
        gw.call(
            &ctx(&["api.example.com"]),
            "net.fetch",
            &json!({ "url": "https://api.example.com/" }),
        )
        .unwrap();
        assert_eq!(transport.calls()[0].pinned.len(), 2);
    }

    #[test]
    fn redirects_are_followed_and_revalidated_hop_by_hop() {
        // 白名单内 → 白名单内：跟随，返回最终 URL 与跳数。
        let transport = StubTransport::new(vec![
            StubResponse::redirect("https://api2.example.com/next"),
            StubResponse::ok("done"),
        ]);
        let gw = gateway(transport.clone(), StubResolver::new(public()));
        let out = gw
            .call(
                &ctx(&["api.example.com", "api2.example.com"]),
                "net.fetch",
                &json!({ "url": "https://api.example.com/" }),
            )
            .unwrap();
        assert_eq!(out["redirects"], 1);
        assert_eq!(out["finalUrl"], "https://api2.example.com/next");
        assert_eq!(transport.calls().len(), 2);

        // 跳出白名单 / 降级到 http / 跳到私网：一律拒绝，且不再发第二跳。
        for (location, want_reason) in [
            ("https://evil.test/", "host_not_allowed"),
            ("http://api.example.com/", "scheme_not_https"),
            ("https://api.example.com:8443/", "port_not_allowed"),
        ] {
            let transport = StubTransport::new(vec![
                StubResponse::redirect(location),
                StubResponse::ok("never"),
            ]);
            let gw = gateway(transport.clone(), StubResolver::new(public()));
            let err = gw
                .call(
                    &ctx(&["api.example.com"]),
                    "net.fetch",
                    &json!({ "url": "https://api.example.com/" }),
                )
                .unwrap_err();
            assert_eq!(code_of(&err), "NETWORK_DENIED", "{location}");
            assert_eq!(reason_of(&err), want_reason, "{location}");
            assert_eq!(transport.calls().len(), 1, "{location}：被拒的跳不得发出");
        }

        // 跳到私网地址（域名在白名单内但解析到内网）。
        let transport = StubTransport::new(vec![
            StubResponse::redirect("https://api2.example.com/"),
            StubResponse::ok("never"),
        ]);
        let resolver = StubResolver::new(public())
            .with("api2.example.com", vec!["169.254.169.254".parse().unwrap()]);
        let gw = gateway(transport.clone(), resolver);
        let err = gw
            .call(
                &ctx(&["api.example.com", "api2.example.com"]),
                "net.fetch",
                &json!({ "url": "https://api.example.com/" }),
            )
            .unwrap_err();
        assert_eq!(reason_of(&err), "address_blocked");
        assert_eq!(transport.calls().len(), 1);

        // 超过 5 跳。
        let script: Vec<StubResponse> = (0..MAX_REDIRECTS + 1)
            .map(|_| StubResponse::redirect("https://api.example.com/next"))
            .collect();
        let transport = StubTransport::new(script);
        let gw = gateway(transport.clone(), StubResolver::new(public()));
        let err = gw
            .call(
                &ctx(&["api.example.com"]),
                "net.fetch",
                &json!({ "url": "https://api.example.com/" }),
            )
            .unwrap_err();
        assert_eq!(reason_of(&err), "too_many_redirects");
        assert_eq!(transport.calls().len(), MAX_REDIRECTS + 1);

        // 无 `Location` 的 3xx：原样返回，不跟随。
        let transport = StubTransport::new(vec![StubResponse {
            status: 302,
            headers: Vec::new(),
            chunks: Vec::new(),
            delay: None,
        }]);
        let gw = gateway(transport.clone(), StubResolver::new(public()));
        let out = gw
            .call(
                &ctx(&["api.example.com"]),
                "net.fetch",
                &json!({ "url": "https://api.example.com/" }),
            )
            .unwrap();
        assert_eq!(out["status"], 302);
        assert_eq!(out["redirects"], 0);
        assert_eq!(transport.calls().len(), 1);

        // 301 / 302 / 303 转为 GET 并丢弃请求体；307 保留。
        let transport = StubTransport::new(vec![
            StubResponse::redirect("https://api2.example.com/"),
            StubResponse::ok("ok"),
        ]);
        let gw = gateway(transport.clone(), StubResolver::new(public()));
        gw.call(
            &ctx(&["api.example.com", "api2.example.com"]),
            "net.fetch",
            &json!({ "url": "https://api.example.com/", "method": "POST", "body": "payload" }),
        )
        .unwrap();
        assert_eq!(transport.calls()[1].method, "GET");
        assert!(transport.calls()[1].body.is_none());
    }

    #[test]
    fn response_limits_cancel_deadline_and_encoding() {
        // 响应体超限：无半截。
        let big = StubResponse {
            status: 200,
            headers: Vec::new(),
            chunks: vec![vec![b'a'; MAX_RESPONSE_BODY_BYTES + 1]],
            delay: None,
        };
        let transport = StubTransport::new(vec![big]);
        let gw = gateway(transport, StubResolver::new(public()));
        let err = gw
            .call(
                &ctx(&["api.example.com"]),
                "net.fetch",
                &json!({ "url": "https://api.example.com/" }),
            )
            .unwrap_err();
        assert_eq!(code_of(&err), "NETWORK_TOO_LARGE");

        // 声明的 Content-Length 超限：早拒。
        let transport = StubTransport::new(vec![StubResponse {
            status: 200,
            headers: vec![(
                "content-length".into(),
                (MAX_RESPONSE_BODY_BYTES + 1).to_string(),
            )],
            chunks: Vec::new(),
            delay: None,
        }]);
        let gw = gateway(transport, StubResolver::new(public()));
        assert_eq!(
            code_of(
                &gw.call(
                    &ctx(&["api.example.com"]),
                    "net.fetch",
                    &json!({ "url": "https://api.example.com/" })
                )
                .unwrap_err()
            ),
            "NETWORK_TOO_LARGE"
        );

        // 响应头超限。
        let headers: Vec<(String, String)> = (0..MAX_RESPONSE_HEADERS + 1)
            .map(|i| (format!("x-{i}"), "v".to_string()))
            .collect();
        let transport = StubTransport::new(vec![StubResponse {
            status: 200,
            headers,
            chunks: Vec::new(),
            delay: None,
        }]);
        let gw = gateway(transport, StubResolver::new(public()));
        assert_eq!(
            code_of(
                &gw.call(
                    &ctx(&["api.example.com"]),
                    "net.fetch",
                    &json!({ "url": "https://api.example.com/" })
                )
                .unwrap_err()
            ),
            "NETWORK_TOO_LARGE"
        );

        // 非 UTF-8 响应体。
        let transport = StubTransport::new(vec![StubResponse {
            status: 200,
            headers: Vec::new(),
            chunks: vec![vec![0xff, 0xfe, b'a']],
            delay: None,
        }]);
        let gw = gateway(transport, StubResolver::new(public()));
        assert_eq!(
            code_of(
                &gw.call(
                    &ctx(&["api.example.com"]),
                    "net.fetch",
                    &json!({ "url": "https://api.example.com/" })
                )
                .unwrap_err()
            ),
            "UNSUPPORTED_ENCODING"
        );

        // 期限：传输层在期限之后才喂数据。
        let transport = StubTransport::new(vec![StubResponse {
            status: 200,
            headers: Vec::new(),
            chunks: vec![b"late".to_vec()],
            delay: Some(Duration::from_millis(60)),
        }]);
        let gw = gateway(transport, StubResolver::new(public()));
        let mut context = ctx(&["api.example.com"]);
        context.deadline = Duration::from_millis(10);
        assert_eq!(
            code_of(
                &gw.call(
                    &context,
                    "net.fetch",
                    &json!({ "url": "https://api.example.com/" })
                )
                .unwrap_err()
            ),
            "NETWORK_TIMEOUT"
        );

        // 取消：停用后下一次调用即 CANCELLED，在途调用在下一个检查点 CANCELLED。
        let transport = StubTransport::new(vec![
            StubResponse {
                status: 200,
                headers: Vec::new(),
                chunks: vec![b"a".to_vec(), b"b".to_vec()],
                delay: Some(Duration::from_millis(30)),
            },
            StubResponse::ok("never"),
        ]);
        let gw = Arc::new(gateway(transport, StubResolver::new(public())));
        let handle = {
            let gw = gw.clone();
            std::thread::spawn(move || {
                gw.call(
                    &ctx(&["api.example.com"]),
                    "net.fetch",
                    &json!({ "url": "https://api.example.com/" }),
                )
            })
        };
        std::thread::sleep(Duration::from_millis(5));
        gw.cancel_plugin("com.example.plugin");
        let err = handle.join().unwrap().unwrap_err();
        assert_eq!(code_of(&err), "CANCELLED");
        // 取消只影响在途那一次：额度已归还，后续调用照常（脚本里还剩一条响应）。
        assert!(
            gw.call(
                &ctx(&["api.example.com"]),
                "net.fetch",
                &json!({ "url": "https://api.example.com/" })
            )
            .is_ok()
        );
    }

    /// 阻塞式传输：停在 `send` 里直到闸门打开（用于并发闸测试）。
    struct GateTransport {
        gate: Arc<(StdMutex<bool>, std::sync::Condvar)>,
        calls: Arc<StdMutex<usize>>,
    }

    impl Transport for GateTransport {
        fn send(
            &self,
            _req: &PreparedRequest,
            sink: &mut dyn ResponseSink,
        ) -> Result<(), TransportError> {
            *self.calls.lock().unwrap() += 1;
            let (lock, cv) = &*self.gate;
            let mut open = lock.lock().unwrap();
            while !*open {
                open = cv.wait(open).unwrap();
            }
            drop(open);
            sink.on_headers(200, &[]).map_err(TransportError::Stopped)?;
            sink.on_chunk(b"ok").map_err(TransportError::Stopped)?;
            Ok(())
        }
    }

    #[test]
    fn concurrency_is_capped_per_plugin() {
        let gate = Arc::new((StdMutex::new(false), std::sync::Condvar::new()));
        let calls = Arc::new(StdMutex::new(0usize));
        let transport = Arc::new(GateTransport {
            gate: gate.clone(),
            calls: calls.clone(),
        });
        let gw = Arc::new(gateway(transport, StubResolver::new(public())));
        let handles: Vec<_> = (0..MAX_CONCURRENCY_PER_PLUGIN)
            .map(|_| {
                let gw = gw.clone();
                std::thread::spawn(move || {
                    gw.call(
                        &ctx(&["api.example.com"]),
                        "net.fetch",
                        &json!({ "url": "https://api.example.com/" }),
                    )
                })
            })
            .collect();
        // 等 4 个调用都进入传输层（在途）。
        let deadline = Instant::now() + Duration::from_secs(5);
        while *calls.lock().unwrap() < MAX_CONCURRENCY_PER_PLUGIN && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(*calls.lock().unwrap(), MAX_CONCURRENCY_PER_PLUGIN);
        // 第 5 个并发调用：RATE_LIMITED，且不发出请求。
        let err = gw
            .call(
                &ctx(&["api.example.com"]),
                "net.fetch",
                &json!({ "url": "https://api.example.com/" }),
            )
            .unwrap_err();
        assert_eq!(code_of(&err), "RATE_LIMITED");
        assert_eq!(
            *calls.lock().unwrap(),
            MAX_CONCURRENCY_PER_PLUGIN,
            "被限的调用不得发出请求"
        );
        // 放行后 4 个在途调用都成功。
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        for handle in handles {
            assert!(handle.join().unwrap().is_ok());
        }
    }

    #[test]
    fn rate_limit_is_a_token_bucket_per_plugin() {
        let gw = gateway(
            StubTransport::new(vec![StubResponse::ok("x"); 16]),
            StubResolver::new(public()),
        );
        // 令牌桶突发 10：前 10 次放行，之后 RATE_LIMITED（并发在途为 0）。
        for i in 0..RATE_BURST as usize {
            gw.call(
                &ctx(&["api.example.com"]),
                "net.fetch",
                &json!({ "url": "https://api.example.com/" }),
            )
            .unwrap_or_else(|e| panic!("第 {i} 次应放行：{e:?}"));
        }
        assert_eq!(
            code_of(
                &gw.call(
                    &ctx(&["api.example.com"]),
                    "net.fetch",
                    &json!({ "url": "https://api.example.com/" })
                )
                .unwrap_err()
            ),
            "RATE_LIMITED"
        );
        // 另一个插件有独立额度。
        let mut other = ctx(&["api.example.com"]);
        other.plugin_id = "com.example.other".into();
        assert!(
            gw.call(
                &other,
                "net.fetch",
                &json!({ "url": "https://api.example.com/" })
            )
            .is_ok()
        );
    }

    #[test]
    fn parameter_errors_and_unknown_methods() {
        let gw = gateway(StubTransport::new(vec![]), StubResolver::new(public()));
        let c = ctx(&["api.example.com"]);
        assert_eq!(
            code_of(&gw.call(&c, "net.write", &json!({})).unwrap_err()),
            "INVALID_COMMAND"
        );
        for params in [
            json!({}),
            json!({ "url": 3 }),
            json!({ "url": "https://api.example.com/", "method": "OPTIONS" }),
            json!({ "url": "https://api.example.com/", "method": 3 }),
            json!({ "url": "https://api.example.com/", "headers": "x" }),
            json!({ "url": "https://api.example.com/", "headers": [{ "name": "host", "value": "evil" }] }),
            json!({ "url": "https://api.example.com/", "headers": [{ "name": "x", "value": "a\r\nb" }] }),
            json!({ "url": "https://api.example.com/", "headers": [{ "name": "bad name", "value": "v" }] }),
            json!({ "url": "https://api.example.com/", "body": 3 }),
            json!({ "url": "https://api.example.com/", "method": "GET", "body": "x" }),
            json!({ "url": "https://api.example.com/", "method": "HEAD", "body": "x" }),
        ] {
            assert_eq!(
                code_of(&gw.call(&c, "net.fetch", &params).unwrap_err()),
                "INVALID_PARAMS",
                "{params}"
            );
        }
        // 请求侧上限。
        let many: Vec<Value> = (0..MAX_REQUEST_HEADERS + 1)
            .map(|i| json!({ "name": format!("x-{i}"), "value": "v" }))
            .collect();
        assert_eq!(
            code_of(
                &gw.call(
                    &c,
                    "net.fetch",
                    &json!({ "url": "https://api.example.com/", "headers": many })
                )
                .unwrap_err()
            ),
            "NETWORK_TOO_LARGE"
        );
        let big_body = "a".repeat(MAX_REQUEST_BODY_BYTES + 1);
        assert_eq!(
            code_of(&gw.call(&c, "net.fetch", &json!({ "url": "https://api.example.com/", "method": "POST", "body": big_body })).unwrap_err()),
            "NETWORK_TOO_LARGE"
        );
    }

    #[test]
    fn method_table_and_timeouts() {
        assert!(is_method("net.fetch"));
        assert!(!is_method("NET.FETCH") && !is_method("net.write") && !is_method("fs.read"));
        assert_eq!(timeout_for("net.fetch"), Some(HOST_CALL_TIMEOUT));
        assert_eq!(timeout_for("fs.read"), None);
    }
}
