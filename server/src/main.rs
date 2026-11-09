use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::os::unix::io::FromRawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PORT: u16 = 3000;

#[derive(Clone)]
struct EnvConfig {
    home_dir: String,
    storage_dir: String,
    agy_bin: String,
    adb_bin: String,
    brain_dir: String,
    app_dir: String,
    sdk_version: u32,
    android_release: String,
    device_brand: String,
    device_model: String,
}

fn getprop(prop: &str) -> String {
    Command::new("getprop")
        .arg(prop)
        .stdin(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn detect_environment() -> EnvConfig {
    let home_dir = env::var("HOME").unwrap_or_else(|_| "/data/data/com.termux/files/home".into());

    let storage_candidates = [
        env::var("EXTERNAL_STORAGE").unwrap_or_default(),
        "/storage/emulated/0".to_string(),
        "/sdcard".to_string(),
        format!("{}/storage/shared", home_dir),
    ];
    let storage_dir = storage_candidates
        .into_iter()
        .find(|p| !p.is_empty() && Path::new(p).exists())
        .unwrap_or_else(|| "/storage/emulated/0".into());

    let agy_candidates = [
        env::var("AGY_BIN").unwrap_or_default(),
        format!("{}/bin/agy", home_dir),
        format!("{}/.local/bin/agy", home_dir),
        "/data/data/com.termux/files/usr/bin/agy".to_string(),
    ];
    let agy_bin = agy_candidates
        .into_iter()
        .find(|p| !p.is_empty() && Path::new(p).exists())
        .unwrap_or_else(|| "agy".into());

    let adb_candidates = [
        env::var("ADB_BIN").unwrap_or_default(),
        format!("{}/bin/adb", home_dir),
        "/data/data/com.termux/files/usr/bin/adb".to_string(),
        format!("{}/.local/bin/adb", home_dir),
    ];
    let adb_bin = adb_candidates
        .into_iter()
        .find(|p| !p.is_empty() && Path::new(p).exists())
        .unwrap_or_else(|| "adb".into());

    let brain_dir = env::var("BRAIN_DIR").unwrap_or_else(|_| format!("{}/.gemini/antigravity-cli/brain", home_dir));
    let app_dir = env::var("APP_DIR").unwrap_or_else(|_| {
        if Path::new(&format!("{}/public", home_dir)).exists() {
            home_dir.clone()
        } else {
            format!("{}/antigravity-app", home_dir)
        }
    });

    let sdk_version = getprop("ro.build.version.sdk").parse::<u32>().unwrap_or(34);
    let android_release = {
        let r = getprop("ro.build.version.release");
        if r.is_empty() { "Android".into() } else { r }
    };
    let device_brand = {
        let b = getprop("ro.product.manufacturer");
        if b.is_empty() { "Generic".into() } else { b }
    };
    let device_model = {
        let m = getprop("ro.product.model");
        if m.is_empty() { "Device".into() } else { m }
    };

    EnvConfig {
        home_dir,
        storage_dir,
        agy_bin,
        adb_bin,
        brain_dir,
        app_dir,
        sdk_version,
        android_release,
        device_brand,
        device_model,
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct MediaItem {
    name: String,
    path: String,
    size: u64,
    mtime: u64,
    album: String,
    #[serde(rename = "isVideo")]
    is_video: bool,
    #[serde(rename = "type")]
    media_type: String,
    url: String,
    #[serde(rename = "thumbUrl")]
    thumb_url: String,
}

#[derive(Clone, Serialize)]
struct ModelInfo {
    id: String,
    name: String,
}

#[derive(Clone, Default)]
struct AdbMdnsCache {
    wifi_ip: String,
    connect_port: u16,
    pair_port: u16,
    last_connect_attempt_ms: u64,
}

struct AppState {
    cfg: EnvConfig,
    gallery: RwLock<(Vec<MediaItem>, u64)>,
    models: RwLock<Vec<ModelInfo>>,
    thumb_cache: RwLock<HashMap<String, Arc<Vec<u8>>>>,
    adb_mdns: RwLock<AdbMdnsCache>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis() as u64
}

fn mtime_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn url_decode(s: &str) -> String {
    let mut bytes = Vec::with_capacity(s.len());
    let mut chars = s.as_bytes().iter().copied();
    while let Some(b) = chars.next() {
        if b == b'%' {
            let h1 = chars.next();
            let h2 = chars.next();
            if let (Some(c1), Some(c2)) = (h1, h2) {
                let hex = [c1, c2];
                if let Ok(hex_str) = std::str::from_utf8(&hex) {
                    if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                        bytes.push(val);
                        continue;
                    }
                }
            }
            bytes.push(b'%');
        } else if b == b'+' {
            bytes.push(b' ');
        } else {
            bytes.push(b);
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn parse_query(query: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let mut it = pair.splitn(2, '=');
        let k = url_decode(it.next().unwrap_or(""));
        let v = url_decode(it.next().unwrap_or(""));
        map.insert(k, v);
    }
    map
}

fn is_image_ext(ext: &str) -> bool {
    matches!(ext, "jpg" | "jpeg" | "png" | "webp" | "gif")
}

fn is_video_ext(ext: &str) -> bool {
    matches!(ext, "mp4" | "webm" | "mov" | "mkv")
}

fn mime_for_path(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "md" | "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn extract_exif_thumbnail(path: &str) -> Option<Vec<u8>> {
    let mut f = File::open(path).ok()?;
    let mut buf = vec![0u8; 65536];
    let n = f.read(&mut buf).ok()?;
    if n < 256 || buf[0] != 0xFF || buf[1] != 0xD8 {
        return None;
    }
    let slice = &buf[..n];
    let mut start_idx = None;
    for i in 4..(slice.len() - 4) {
        if slice[i] == 0xFF && slice[i + 1] == 0xD8 && slice[i + 2] == 0xFF {
            start_idx = Some(i);
            break;
        }
    }
    let start = start_idx?;
    for j in (start + 128)..(slice.len() - 1) {
        if slice[j] == 0xFF && slice[j + 1] == 0xD9 {
            return Some(slice[start..=j + 1].to_vec());
        }
    }
    None
}

fn scan_gallery_fs(cfg: &EnvConfig) -> Vec<MediaItem> {
    let st = &cfg.storage_dir;
    let uploads_dir = format!("{}/uploads", cfg.app_dir);
    let roots = vec![
        (format!("{}/DCIM/Camera", st), "camera"),
        (format!("{}/DCIM/Screenshots", st), "screenshots"),
        (format!("{}/Pictures/Screenshots", st), "screenshots"),
        (format!("{}/Pictures", st), "pictures"),
        (format!("{}/Download", st), "downloads"),
        (format!("{}/Movies", st), "videos"),
        (format!("{}/WhatsApp/Media/WhatsApp Images", st), "pictures"),
        (format!("{}/Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Images", st), "pictures"),
        (uploads_dir, "camera"),
    ];

    let mut seen = HashSet::new();
    let mut items = Vec::with_capacity(512);

    fn walk(
        dir: &Path,
        album: &str,
        depth: usize,
        seen: &mut HashSet<String>,
        items: &mut Vec<MediaItem>,
    ) {
        if depth > 2 || !dir.exists() {
            return;
        }
        let entries = match fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return,
        };
        for ent in entries.flatten() {
            let file_name = ent.file_name().to_string_lossy().into_owned();
            if file_name.starts_with('.') || file_name == "Android" || file_name == "node_modules" || file_name == "Sent" || file_name == "Private" {
                continue;
            }
            let full_path = ent.path();
            let full_str = full_path.to_string_lossy().into_owned();
            if seen.contains(&full_str) {
                continue;
            }
            if let Ok(ft) = ent.file_type() {
                if ft.is_dir() {
                    walk(&full_path, album, depth + 1, seen, items);
                } else if ft.is_file() {
                    let ext = full_path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let is_img = is_image_ext(&ext);
                    let is_vid = is_video_ext(&ext);
                    if is_img || is_vid {
                        if let Ok(meta) = ent.metadata() {
                            let size = meta.len();
                            if size == 0 {
                                continue;
                            }
                            seen.insert(full_str.clone());
                            let encoded = url_encode(&full_str);
                            items.push(MediaItem {
                                name: file_name,
                                path: full_str,
                                size,
                                mtime: mtime_ms(&meta),
                                album: if is_vid { "videos".into() } else { album.into() },
                                is_video: is_vid,
                                media_type: if is_vid { "video".into() } else { "image".into() },
                                url: format!("/api/fs-raw?path={}", encoded),
                                thumb_url: format!("/api/thumb?path={}", encoded),
                            });
                        }
                    }
                }
            }
        }
    }

    for (r_dir, album) in roots {
        walk(Path::new(&r_dir), album, 0, &mut seen, &mut items);
    }

    items.sort_unstable_by(|a, b| b.mtime.cmp(&a.mtime));
    items
}

fn get_gallery_cached(state: &Arc<AppState>, force: bool) -> Vec<MediaItem> {
    let now = now_ms();
    if !force {
        if let Ok(guard) = state.gallery.read() {
            if !guard.0.is_empty() {
                let items = guard.0.clone();
                if now.saturating_sub(guard.1) > 120_000 {
                    let st = state.clone();
                    thread::spawn(move || {
                        let fresh = scan_gallery_fs(&st.cfg);
                        if let Ok(mut w) = st.gallery.write() {
                            *w = (fresh, now_ms());
                        }
                    });
                }
                return items;
            }
        }
    }
    let items = scan_gallery_fs(&state.cfg);
    if let Ok(mut guard) = state.gallery.write() {
        *guard = (items.clone(), now);
    }
    items
}

fn get_models_cached(state: &Arc<AppState>) -> Vec<ModelInfo> {
    if let Ok(guard) = state.models.read() {
        if !guard.is_empty() {
            return guard.clone();
        }
    }
    let mut models = Vec::new();
    let prefix = std::env::var("PREFIX").unwrap_or_else(|_| format!("{}/usr", state.cfg.app_dir));
    let path = std::env::var("PATH").unwrap_or_default();
    let ld_path = std::env::var("LD_LIBRARY_PATH").unwrap_or_default();
    let tmp_dir = std::env::var("TMPDIR").unwrap_or_else(|_| format!("{}/tmp", prefix));
    let shell_bin = std::env::var("SHELL").unwrap_or_else(|_| format!("{}/bin/bash", prefix));

    if let Ok(out) = Command::new(&state.cfg.agy_bin)
        .env("PREFIX", &prefix)
        .env("HOME", &state.cfg.home_dir)
        .env("PATH", format!("{}/bin:{}:/system/bin:/system/xbin", prefix, path))
        .env("LD_LIBRARY_PATH", format!("{}/lib:{}:/system/lib64", prefix, ld_path))
        .env("TMPDIR", &tmp_dir)
        .env("SHELL", &shell_bin)
        .arg("models")
        .current_dir(&state.cfg.home_dir)
        .stdin(Stdio::null())
        .output()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            let cleaned = line
                .replace('\r', "")
                .replace("Fetching available models...", "");
            let trimmed = cleaned.trim().trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
            if trimmed.is_empty() || trimmed.contains("ERROR:") || trimmed.contains("Fetching") {
                continue;
            }
            let mut parts = trimmed.splitn(2, char::is_whitespace);
            let id = parts.next().unwrap_or("").trim();
            let name = parts.next().unwrap_or(id).trim();
            if !id.is_empty() {
                models.push(ModelInfo {
                    id: id.to_string(),
                    name: name.to_string(),
                });
            }
        }
    }
    if models.is_empty() {
        models = vec![
            ModelInfo { id: "gemini-3.8-flash-medium".into(), name: "Gemini 3.8 Flash (Medium)".into() },
            ModelInfo { id: "gemini-4-argon-medium".into(), name: "Gemini 4 Argon (Medium)".into() },
            ModelInfo { id: "gemini-4-argon-high".into(), name: "Gemini 4 Argon (High)".into() },
            ModelInfo { id: "claude-sonnet-5-5-high".into(), name: "Claude Sonnet 5.5 (High)".into() },
            ModelInfo { id: "claude-opus-5-5-high".into(), name: "Claude Opus 5.5 (High)".into() },
        ];
    }
    if let Ok(mut guard) = state.models.write() {
        *guard = models.clone();
    }
    models
}

// Universal ADB Helpers (Android 7..15) + Multicast 5353 mDNS Listener
extern "C" {
    fn socket(domain: i32, ty: i32, protocol: i32) -> i32;
    fn setsockopt(sockfd: i32, level: i32, optname: i32, optval: *const i32, optlen: u32) -> i32;
    fn bind(sockfd: i32, addr: *const u8, addrlen: u32) -> i32;
    fn close(fd: i32) -> i32;
}

#[repr(C)]
struct SockAddrIn {
    sin_family: u16,
    sin_port: u16,
    sin_addr: u32,
    sin_zero: [u8; 8],
}

fn bind_mdns_multicast_5353() -> Option<UdpSocket> {
    unsafe {
        let fd = socket(2, 2, 0); // AF_INET=2, SOCK_DGRAM=2
        if fd < 0 {
            return None;
        }
        let yes: i32 = 1;
        let _ = setsockopt(fd, 1, 2, &yes, 4); // SOL_SOCKET=1, SO_REUSEADDR=2
        let _ = setsockopt(fd, 1, 15, &yes, 4); // SOL_SOCKET=1, SO_REUSEPORT=15

        let addr = SockAddrIn {
            sin_family: 2,
            sin_port: 5353u16.to_be(),
            sin_addr: 0,
            sin_zero: [0; 8],
        };
        if bind(fd, &addr as *const SockAddrIn as *const u8, 16) != 0 {
            let _ = close(fd);
            return None;
        }
        let sock = UdpSocket::from_raw_fd(fd);
        let _ = sock.join_multicast_v4(&Ipv4Addr::new(224, 0, 0, 251), &Ipv4Addr::UNSPECIFIED);
        Some(sock)
    }
}

fn build_mdns_ptr_query(service_name: &str, unicast_response: bool) -> Vec<u8> {
    let mut pkt = vec![0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    for part in service_name.split('.') {
        pkt.push(part.len() as u8);
        pkt.extend_from_slice(part.as_bytes());
    }
    let qclass_hi = if unicast_response { 0x80 } else { 0x00 };
    pkt.extend_from_slice(&[0x00, 0x00, 0x0c, qclass_hi, 0x01]);
    pkt
}

fn parse_mdns_packet(pkt: &[u8], src_ip: String, cached: &mut AdbMdnsCache) {
    let n = pkt.len();
    if n <= 24 {
        return;
    }
    // Only process DNS Responses (QR bit = 1)
    if (pkt[2] & 0x80) == 0 {
        return;
    }
    let ascii = String::from_utf8_lossy(pkt);
    let has_pair = ascii.contains("_adb-tls-pairing");
    let has_conn = ascii.contains("_adb-tls-connect");
    if !has_pair && !has_conn {
        return;
    }
    if !src_ip.is_empty() && src_ip != "0.0.0.0" && src_ip != "127.0.0.1" {
        cached.wifi_ip = src_ip;
    }
    for i in 12..(n.saturating_sub(16)) {
        if pkt[i] == 0x00
            && pkt[i + 1] == 0x21
            && pkt[i + 2] == 0x00
            && (pkt[i + 3] == 0x01 || pkt[i + 3] == 0x81)
        {
            let port = u16::from_be_bytes([pkt[i + 14], pkt[i + 15]]);
            if port > 1024 {
                let prefix = String::from_utf8_lossy(&pkt[..i]);
                let last_pair = prefix.rfind("_adb-tls-pairing");
                let last_conn = prefix.rfind("_adb-tls-connect");
                match (last_pair, last_conn) {
                    (Some(p), Some(c)) => {
                        if p > c {
                            cached.pair_port = port;
                        } else {
                            cached.connect_port = port;
                        }
                    }
                    (Some(_), None) => cached.pair_port = port,
                    (None, Some(_)) => cached.connect_port = port,
                    (None, None) => {
                        if has_pair && port != cached.connect_port {
                            cached.pair_port = port;
                        } else if has_conn {
                            cached.connect_port = port;
                        }
                    }
                }
            }
        }
    }
}

fn discover_adb_mdns(state: &Arc<AppState>) -> AdbMdnsCache {
    let mut cached = state
        .adb_mdns
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();

    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        let _ = sock.set_read_timeout(Some(Duration::from_millis(240)));
        for svc in ["_adb-tls-pairing._tcp.local", "_adb-tls-connect._tcp.local"] {
            let _ = sock.send_to(&build_mdns_ptr_query(svc, true), "224.0.0.251:5353");
            let _ = sock.send_to(&build_mdns_ptr_query(svc, false), "224.0.0.251:5353");
        }

        let mut buf = [0u8; 1500];
        let start = now_ms();
        while now_ms().saturating_sub(start) < 280 {
            match sock.recv_from(&mut buf) {
                Ok((n, src)) => {
                    parse_mdns_packet(&buf[..n], src.ip().to_string(), &mut cached);
                }
                _ => break,
            }
        }
    }

    if let Ok(mut w) = state.adb_mdns.write() {
        if !cached.wifi_ip.is_empty() {
            w.wifi_ip = cached.wifi_ip.clone();
        }
        if cached.connect_port > 0 {
            w.connect_port = cached.connect_port;
        }
        if cached.pair_port > 0 {
            w.pair_port = cached.pair_port;
        }
        cached = w.clone();
    }
    cached
}

fn check_adb_devices(adb_bin: &str) -> (bool, Vec<Value>, String) {
    let out = Command::new(adb_bin)
        .arg("devices")
        .arg("-l")
        .stdin(Stdio::null())
        .output();

    let mut devices = Vec::new();
    let mut connected = false;
    let mut raw_output = String::new();

    if let Ok(o) = out {
        raw_output = String::from_utf8_lossy(&o.stdout).to_string();
        for line in raw_output.lines().skip(1) {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('*') {
                continue;
            }
            let mut parts = trimmed.split_whitespace();
            let serial = parts.next().unwrap_or("");
            let state_str = parts.next().unwrap_or("");
            if state_str == "device" {
                connected = true;
            }
            devices.push(json!({
                "serial": serial,
                "state": state_str,
                "raw": trimmed
            }));
        }
    }
    (connected, devices, raw_output)
}

fn adb_status(state: &Arc<AppState>) -> Value {
    let cfg = &state.cfg;
    let mdns = discover_adb_mdns(state);
    let (mut connected, mut devices, mut raw_output) = check_adb_devices(&cfg.adb_bin);

    // Automatic zero-click connection if Wireless Debugging is ON and already paired!
    if !connected && mdns.connect_port > 0 && !mdns.wifi_ip.is_empty() {
        let now = now_ms();
        let should_try = state
            .adb_mdns
            .read()
            .map(|g| now.saturating_sub(g.last_connect_attempt_ms) > 4000)
            .unwrap_or(true);
        if should_try {
            if let Ok(mut w) = state.adb_mdns.write() {
                w.last_connect_attempt_ms = now;
            }
            let target = format!("{}:{}", mdns.wifi_ip, mdns.connect_port);
            let _ = Command::new(&cfg.adb_bin)
                .args(["connect", &target])
                .stdin(Stdio::null())
                .output();
            let res = check_adb_devices(&cfg.adb_bin);
            connected = res.0;
            devices = res.1;
            raw_output = res.2;
        }
    }

    let adbd_running = getprop("init.svc.adbd") == "running";

    json!({
        "sdk": cfg.sdk_version,
        "release": cfg.android_release,
        "brand": cfg.device_brand,
        "model": cfg.device_model,
        "storageRoot": cfg.storage_dir,
        "homeDir": cfg.home_dir,
        "supportsWirelessPair": cfg.sdk_version >= 30,
        "adbdRunning": adbd_running,
        "wirelessDebuggingDetected": mdns.connect_port > 0,
        "pairingDialogDetected": mdns.pair_port > 0,
        "detectedIp": mdns.wifi_ip,
        "detectedConnectPort": mdns.connect_port,
        "detectedPairPort": mdns.pair_port,
        "connected": connected,
        "devices": devices,
        "raw": raw_output.trim()
    })
}

fn adb_pair(state: &Arc<AppState>, host: &str, port: &str, code: &str) -> Value {
    let cfg = &state.cfg;

    // Support "code port" in a single string (e.g. from notification bar reply)
    let mut clean_code = code.trim().to_string();
    let mut explicit_port = port.trim().to_string();
    let parts: Vec<&str> = code
        .split(|c: char| c.is_whitespace() || c == ':' || c == '-')
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() >= 2 {
        clean_code = parts[0].to_string();
        if explicit_port.is_empty() || explicit_port == "auto" {
            explicit_port = parts[1].to_string();
        }
    }

    let mut mdns = discover_adb_mdns(state);
    if (explicit_port.is_empty() || explicit_port == "auto") && mdns.pair_port == 0 {
        for _ in 0..3 {
            thread::sleep(Duration::from_millis(180));
            mdns = discover_adb_mdns(state);
            if mdns.pair_port > 0 {
                break;
            }
        }
    }

    let resolved_host = if !host.trim().is_empty() && host.trim() != "127.0.0.1" && host.trim() != "auto" {
        host.trim().to_string()
    } else if !mdns.wifi_ip.is_empty() {
        mdns.wifi_ip.clone()
    } else {
        "127.0.0.1".to_string()
    };

    let resolved_port = if !explicit_port.is_empty() && explicit_port != "auto" {
        explicit_port
    } else if mdns.pair_port > 0 {
        mdns.pair_port.to_string()
    } else {
        String::new()
    };

    if resolved_port.is_empty() {
        return json!({
            "ok": false,
            "needsSplitScreen": true,
            "output": "Digite o código pela Barra de Notificação com a tela de código aberta (ou informe código + porta)."
        });
    }

    let target = format!("{}:{}", resolved_host, resolved_port);
    let out = Command::new(&cfg.adb_bin)
        .arg("pair")
        .arg(&target)
        .arg(&clean_code)
        .stdin(Stdio::null())
        .output();

    match out {
        Ok(o) => {
            let stdout = String::from_utf8_lossy(&o.stdout).to_string();
            let stderr = String::from_utf8_lossy(&o.stderr).to_string();
            let mut combined = format!("{}\n{}", stdout, stderr).trim().to_string();
            let mut ok = combined.to_ascii_lowercase().contains("successfully paired");

            // Fallback to 127.0.0.1 if Wi-Fi IP failed
            if !ok && resolved_host != "127.0.0.1" {
                let local_target = format!("127.0.0.1:{}", resolved_port);
                if let Ok(o2) = Command::new(&cfg.adb_bin)
                    .args(["pair", &local_target, &clean_code])
                    .stdin(Stdio::null())
                    .output()
                {
                    let c2 = format!(
                        "{}\n{}",
                        String::from_utf8_lossy(&o2.stdout),
                        String::from_utf8_lossy(&o2.stderr)
                    )
                    .trim()
                    .to_string();
                    if c2.to_ascii_lowercase().contains("successfully paired") {
                        ok = true;
                        combined = c2;
                    }
                }
            }

            // Automatically connect immediately after pairing!
            if ok {
                let mdns_after = discover_adb_mdns(state);
                if mdns_after.connect_port > 0 {
                    let ip_to_use = if !mdns_after.wifi_ip.is_empty() {
                        mdns_after.wifi_ip
                    } else {
                        resolved_host
                    };
                    let conn_target = format!("{}:{}", ip_to_use, mdns_after.connect_port);
                    if let Ok(co) = Command::new(&cfg.adb_bin)
                        .args(["connect", &conn_target])
                        .stdin(Stdio::null())
                        .output()
                    {
                        let c_out = String::from_utf8_lossy(&co.stdout).trim().to_string();
                        combined = format!("{}\n{}", combined, c_out);
                    }
                }
            }

            json!({
                "ok": ok,
                "output": combined,
                "status": adb_status(state)
            })
        }
        Err(e) => json!({ "ok": false, "output": e.to_string() }),
    }
}

fn adb_connect(state: &Arc<AppState>, host: &str, port: &str) -> Value {
    let cfg = &state.cfg;
    let mdns = discover_adb_mdns(state);

    let resolved_host = if !host.trim().is_empty() && host.trim() != "127.0.0.1" && host.trim() != "auto" {
        host.trim().to_string()
    } else if !mdns.wifi_ip.is_empty() {
        mdns.wifi_ip.clone()
    } else {
        "127.0.0.1".to_string()
    };

    let resolved_port = if !port.trim().is_empty() && port.trim() != "auto" {
        port.trim().to_string()
    } else if mdns.connect_port > 0 {
        mdns.connect_port.to_string()
    } else {
        "5555".to_string()
    };

    let target = format!("{}:{}", resolved_host, resolved_port);
    let out = Command::new(&cfg.adb_bin)
        .arg("connect")
        .arg(&target)
        .stdin(Stdio::null())
        .output();

    match out {
        Ok(o) => {
            let stdout = String::from_utf8_lossy(&o.stdout).to_string();
            let stderr = String::from_utf8_lossy(&o.stderr).to_string();
            let combined = format!("{}\n{}", stdout, stderr).trim().to_string();
            let ok = combined.to_ascii_lowercase().contains("connected to");
            json!({
                "ok": ok,
                "output": combined,
                "status": adb_status(state)
            })
        }
        Err(e) => json!({ "ok": false, "output": e.to_string() }),
    }
}

fn spawn_native_pair_notification(cfg: &EnvConfig) {
    let jar_path = format!("{}/adb-helper.jar", cfg.app_dir);
    if !Path::new(&jar_path).exists() {
        return;
    }
    let _ = Command::new("pkill")
        .args(["-f", "AdbNativeHelper"])
        .stdin(Stdio::null())
        .output();
    let _ = Command::new("chmod")
        .args(["0400", &jar_path])
        .stdin(Stdio::null())
        .output();
    let _ = Command::new("/system/bin/app_process")
        .env("CLASSPATH", &jar_path)
        .env_remove("LD_LIBRARY_PATH")
        .env_remove("LD_PRELOAD")
        .args(["-Xnoimage-dex2oat", "/", "AdbNativeHelper"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn adb_action(state: &Arc<AppState>, action: &str, custom_cmd: &str) -> Value {
    let cfg = &state.cfg;
    match action {
        "start_native_pair_notification" => {
            // Spawn the native Android RemoteInput notification helper
            spawn_native_pair_notification(cfg);
            json!({
                "ok": true,
                "output": "Notificação com botão 'Digitar Código' enviada para a barra de status."
            })
        }
        "open_dev_settings" | "highlight_wireless_adb" | "open_wireless_pair" => {
            spawn_native_pair_notification(cfg);
            thread::sleep(Duration::from_millis(150));
            let _ = Command::new("am")
                .args([
                    "start",
                    "-a",
                    "android.settings.APPLICATION_DEVELOPMENT_SETTINGS",
                    "--es",
                    ":settings:fragment_args_key",
                    "toggle_adb_wireless",
                    "-f",
                    "0x10000000",
                ])
                .stdin(Stdio::null())
                .output();
            json!({
                "ok": true,
                "output": "Notificação criada e tela de Depuração Sem Fio acionada."
            })
        }
        "highlight_build_number" => {
            // Opens About Phone and scrolls/blinks Build Number or MIUI version
            let arg_key = if cfg.device_brand.to_ascii_lowercase().contains("xiaomi")
                || cfg.device_brand.to_ascii_lowercase().contains("redmi")
                || cfg.device_brand.to_ascii_lowercase().contains("poco")
            {
                "miui_version"
            } else {
                "build_number"
            };
            let _ = Command::new("am")
                .args([
                    "start",
                    "-a",
                    "android.settings.DEVICE_INFO_SETTINGS",
                    "--es",
                    ":settings:fragment_args_key",
                    arg_key,
                ])
                .stdin(Stdio::null())
                .output();
            json!({
                "ok": true,
                "output": "Tela 'Sobre o telefone' aberta. Toque 7 vezes no item destacado para ativar o Modo Desenvolvedor."
            })
        }
        "screenshot" => {
            let filename = format!("adb_screen_{}.png", now_ms());
            let full_path = format!("{}/uploads/{}", cfg.app_dir, filename);
            let out = Command::new(&cfg.adb_bin)
                .args(["exec-out", "screencap", "-p"])
                .stdin(Stdio::null())
                .output();
            if let Ok(o) = out {
                if o.stdout.len() > 100 && o.stdout.starts_with(b"\x89PNG") {
                    let _ = fs::write(&full_path, &o.stdout);
                    if let Ok(mut g) = state.gallery.write() {
                        g.1 = 0;
                    }
                    let enc = url_encode(&full_path);
                    return json!({
                        "ok": true,
                        "output": "Screenshot capturada via ADB!",
                        "file": {
                            "originalName": filename,
                            "path": full_path,
                            "size": o.stdout.len(),
                            "type": "image",
                            "url": format!("/api/fs-raw?path={}", enc),
                            "thumbUrl": format!("/api/thumb?path={}", enc)
                        }
                    });
                }
            }
            json!({ "ok": false, "output": "Falha ao capturar tela (verifique se o ADB está conectado)." })
        }
        "battery" => {
            let out = Command::new(&cfg.adb_bin)
                .args(["shell", "dumpsys", "battery"])
                .stdin(Stdio::null())
                .output();
            let text = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            json!({ "ok": !text.is_empty(), "output": text.trim() })
        }
        "apps" => {
            let out = Command::new(&cfg.adb_bin)
                .args(["shell", "pm", "list", "packages", "-3"])
                .stdin(Stdio::null())
                .output();
            let text = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            json!({ "ok": !text.is_empty(), "output": text.trim() })
        }
        "shell" => {
            let out = Command::new(&cfg.adb_bin)
                .arg("shell")
                .arg(custom_cmd)
                .stdin(Stdio::null())
                .output();
            match out {
                Ok(o) => {
                    let s = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
                    json!({ "ok": o.status.success(), "output": s.trim() })
                }
                Err(e) => json!({ "ok": false, "output": e.to_string() }),
            }
        }
        _ => json!({ "ok": false, "output": "Ação desconhecida" }),
    }
}

fn clean_user_text(raw: &str) -> String {
    if let (Some(s), Some(e)) = (raw.find("<USER_REQUEST>"), raw.find("</USER_REQUEST>")) {
        if e > s + 14 {
            return raw[s + 14..e].trim().to_string();
        }
    }
    raw.trim().to_string()
}

fn get_sessions_list(cfg: &EnvConfig) -> Value {
    let mut sessions = Vec::new();
    let entries = match fs::read_dir(&cfg.brain_dir) {
        Ok(e) => e,
        Err(_) => return json!([]),
    };

    for ent in entries.flatten() {
        if !ent.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let s_id = ent.file_name().to_string_lossy().into_owned();
        let s_dir = ent.path();
        let transcript_path = s_dir.join(".system_generated/logs/transcript.jsonl");

        let mut title = format!("Sessão {}", &s_id.chars().take(6).collect::<String>());
        let mut updated_at = ent.metadata().map(|m| mtime_ms(&m)).unwrap_or(0);
        let mut message_count = 0usize;
        let mut artifacts_count = 0usize;

        if let Ok(files) = fs::read_dir(&s_dir) {
            for f in files.flatten() {
                if f.file_name().to_string_lossy().ends_with(".md") {
                    artifacts_count += 1;
                }
            }
        }

        if transcript_path.exists() {
            if let Ok(meta) = fs::metadata(&transcript_path) {
                updated_at = mtime_ms(&meta);
            }
            if let Ok(file) = File::open(&transcript_path) {
                let reader = BufReader::new(file);
                let mut found_title = false;
                for line in reader.lines().flatten() {
                    if line.trim().is_empty() {
                        continue;
                    }
                    message_count += 1;
                    if !found_title && line.contains("\"USER_INPUT\"") {
                        if let Ok(row) = serde_json::from_str::<Value>(&line) {
                            if let Some(content) = row.get("content").and_then(|c| c.as_str()) {
                                let cleaned = clean_user_text(content);
                                let without_attach = cleaned
                                    .lines()
                                    .filter(|l| !l.starts_with("[Arquivo anexado"))
                                    .collect::<Vec<_>>()
                                    .join(" ")
                                    .trim()
                                    .to_string();
                                if !without_attach.is_empty() {
                                    title = without_attach.chars().take(60).collect();
                                    found_title = true;
                                }
                            }
                        }
                    }
                }
            }
        }

        sessions.push((
            updated_at,
            json!({
                "id": s_id,
                "title": title,
                "updatedAt": updated_at,
                "messageCount": message_count,
                "artifactsCount": artifacts_count
            }),
        ));
    }

    sessions.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    Value::Array(sessions.into_iter().map(|(_, v)| v).collect())
}

fn get_session_details(cfg: &EnvConfig, id: &str) -> Option<Value> {
    let s_dir = Path::new(&cfg.brain_dir).join(id);
    if !s_dir.exists() {
        return None;
    }
    let transcript_path = s_dir.join(".system_generated/logs/transcript.jsonl");
    let mut messages = Vec::new();
    let mut artifacts = Vec::new();

    if let Ok(files) = fs::read_dir(&s_dir) {
        for f in files.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if name.ends_with(".md") {
                if let Ok(meta) = f.metadata() {
                    artifacts.push(json!({
                        "name": name,
                        "size": meta.len(),
                        "updatedAt": mtime_ms(&meta)
                    }));
                }
            }
        }
    }

    if let Ok(file) = File::open(&transcript_path) {
        let reader = BufReader::new(file);
        for line in reader.lines().flatten() {
            if let Ok(row) = serde_json::from_str::<Value>(&line) {
                let rtype = row.get("type").and_then(|v| v.as_str()).unwrap_or("");
                if rtype == "USER_INPUT" {
                    let raw = clean_user_text(row.get("content").and_then(|v| v.as_str()).unwrap_or(""));
                    let mut attachments = Vec::new();
                    let mut clean_lines = Vec::new();
                    for l in raw.lines() {
                        if l.starts_with("[Arquivo anexado pelo usuário em: ") {
                            if let Some(rest) = l.strip_prefix("[Arquivo anexado pelo usuário em: ") {
                                if let Some((p, rem)) = rest.split_once(" (nome original: ") {
                                    let orig = rem.split(')').next().unwrap_or("arquivo");
                                    let enc = url_encode(p);
                                    attachments.push(json!({
                                        "path": p,
                                        "originalName": orig,
                                        "url": format!("/api/fs-raw?path={}", enc),
                                        "thumbUrl": format!("/api/thumb?path={}", enc)
                                    }));
                                    continue;
                                }
                            }
                        }
                        clean_lines.push(l);
                    }
                    let body = clean_lines.join("\n").trim().to_string();
                    if !body.is_empty() || !attachments.is_empty() {
                        messages.push(json!({
                            "role": "user",
                            "content": body,
                            "attachments": attachments,
                            "created_at": row.get("created_at")
                        }));
                    }
                } else if rtype == "PLANNER_RESPONSE" {
                    let content = row.get("content").and_then(|v| v.as_str()).unwrap_or("");
                    let thinking = row.get("thinking").and_then(|v| v.as_str()).unwrap_or("");
                    let tool_calls = row.get("tool_calls").cloned().unwrap_or(json!([]));
                    if !content.is_empty() || !thinking.is_empty() || tool_calls.as_array().map(|a| !a.is_empty()).unwrap_or(false) {
                        messages.push(json!({
                            "role": "assistant",
                            "content": content,
                            "thinking": thinking,
                            "tool_calls": tool_calls,
                            "created_at": row.get("created_at")
                        }));
                    }
                }
            }
        }
    }

    Some(json!({
        "id": id,
        "messages": messages,
        "artifacts": artifacts
    }))
}

fn browse_dir(cfg: &EnvConfig, target: &str) -> Value {
    let path = if Path::new(target).exists() {
        PathBuf::from(target)
    } else {
        PathBuf::from(&cfg.storage_dir)
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();

    if let Ok(entries) = fs::read_dir(&path) {
        for ent in entries.flatten() {
            let name = ent.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let full = ent.path().to_string_lossy().into_owned();
            if let Ok(meta) = ent.metadata() {
                let is_dir = meta.is_dir();
                let mtime = mtime_ms(&meta);
                let ext = ent
                    .path()
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let item = json!({
                    "name": name,
                    "path": full,
                    "isDir": is_dir,
                    "size": if is_dir { 0 } else { meta.len() },
                    "mtime": mtime,
                    "ext": ext,
                    "isImage": is_image_ext(&ext),
                    "isVideo": is_video_ext(&ext),
                    "url": if is_dir { Value::Null } else { Value::String(format!("/api/fs-raw?path={}", url_encode(&full))) },
                    "thumbUrl": if is_dir { Value::Null } else { Value::String(format!("/api/thumb?path={}", url_encode(&full))) }
                });
                if is_dir {
                    dirs.push((mtime, item));
                } else {
                    files.push((mtime, item));
                }
            }
        }
    }

    dirs.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    files.sort_unstable_by(|a, b| b.0.cmp(&a.0));

    let all: Vec<Value> = dirs.into_iter().chain(files).take(250).map(|(_, v)| v).collect();
    let current_str = path.to_string_lossy().into_owned();
    let parent_str = path
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|p| !p.is_empty() && p != &current_str);

    json!({
        "currentDir": current_str,
        "parentDir": parent_str,
        "items": all
    })
}

fn send_json(mut stream: &TcpStream, status: u16, val: &Value) {
    let body = serde_json::to_vec(val).unwrap_or_default();
    let status_text = if status == 200 { "OK" } else { "Error" };
    let header = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status, status_text, body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(&body);
}

fn send_bytes(mut stream: &TcpStream, status: u16, mime: &str, cache: &str, bytes: &[u8]) {
    let header = format!(
        "HTTP/1.1 {} OK\r\nContent-Type: {}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status, mime, cache, bytes.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(bytes);
}

fn serve_file_stream(mut stream: &TcpStream, file_path: &str, range_header: Option<&str>, cache: &str) {
    let mut file = match File::open(file_path) {
        Ok(f) => f,
        Err(_) => {
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot Found");
            return;
        }
    };
    let size = match file.metadata() {
        Ok(m) if m.is_file() => m.len(),
        _ => {
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot Found");
            return;
        }
    };
    let mime = mime_for_path(file_path);

    if let Some(r) = range_header {
        if let Some(spec) = r.strip_prefix("bytes=") {
            let mut parts = spec.splitn(2, '-');
            let start: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let end: u64 = parts
                .next()
                .and_then(|s| if s.is_empty() { None } else { s.parse().ok() })
                .unwrap_or_else(|| (start + 2 * 1024 * 1024).min(size.saturating_sub(1)));
            if start < size {
                let end = end.min(size - 1);
                let chunk_len = end - start + 1;
                let header = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: {}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nCache-Control: {}\r\nConnection: close\r\n\r\n",
                    mime, start, end, size, chunk_len, cache
                );
                let _ = stream.write_all(header.as_bytes());
                if file.seek(SeekFrom::Start(start)).is_ok() {
                    let mut take = file.take(chunk_len);
                    let _ = std::io::copy(&mut take, &mut stream);
                }
                return;
            }
        }
    }

    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nAccept-Ranges: bytes\r\nPermissions-Policy: camera=*, microphone=*\r\nContent-Length: {}\r\nCache-Control: {}\r\nConnection: close\r\n\r\n",
        mime, size, cache
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = std::io::copy(&mut file, &mut stream);
}

fn handle_client(mut stream: TcpStream, state: Arc<AppState>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = request_line.trim().split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_uri = parts.next().unwrap_or("/");

    let mut content_length = 0usize;
    let mut range_header: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("content-length:") {
            content_length = v.trim().parse().unwrap_or(0);
        } else if let Some(v) = lower.strip_prefix("range:") {
            range_header = Some(v.trim().to_string());
        }
    }

    if method == "OPTIONS" {
        let _ = stream.write_all(b"HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nConnection: close\r\n\r\n");
        return;
    }

    let (pathname, query_str) = match raw_uri.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_uri, ""),
    };
    let query = parse_query(query_str);

    // ADB Endpoints
    if pathname == "/api/adb/status" && method == "GET" {
        send_json(&stream, 200, &adb_status(&state));
        return;
    }

    if pathname == "/api/adb/pair" && method == "POST" {
        let mut body = vec![0u8; content_length];
        let _ = reader.read_exact(&mut body);
        let v: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
        let host = v.get("host").and_then(|x| x.as_str()).unwrap_or("");
        let port = v.get("port").and_then(|x| x.as_str()).unwrap_or("");
        let code = v.get("code").and_then(|x| x.as_str()).unwrap_or("");
        send_json(&stream, 200, &adb_pair(&state, host, port, code));
        return;
    }

    if pathname == "/api/adb/connect" && method == "POST" {
        let mut body = vec![0u8; content_length];
        let _ = reader.read_exact(&mut body);
        let v: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
        let host = v.get("host").and_then(|x| x.as_str()).unwrap_or("");
        let port = v.get("port").and_then(|x| x.as_str()).unwrap_or("");
        send_json(&stream, 200, &adb_connect(&state, host, port));
        return;
    }

    if pathname == "/api/adb/action" && method == "POST" {
        let mut body = vec![0u8; content_length];
        let _ = reader.read_exact(&mut body);
        let v: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
        let action = v.get("action").and_then(|x| x.as_str()).unwrap_or("");
        let cmd = v.get("command").and_then(|x| x.as_str()).unwrap_or("");
        send_json(&stream, 200, &adb_action(&state, action, cmd));
        return;
    }

    // Standard Endpoints
    if pathname == "/api/health" {
        send_json(&stream, 200, &json!({ "ok": true, "pid": std::process::id() }));
        return;
    }

    if pathname == "/api/models" && method == "GET" {
        let models = get_models_cached(&state);
        send_json(&stream, 200, &json!(models));
        return;
    }

    if pathname == "/api/sessions" && method == "GET" {
        let sessions = get_sessions_list(&state.cfg);
        send_json(&stream, 200, &sessions);
        return;
    }

    if pathname == "/api/gallery" && method == "GET" {
        let album = query.get("album").map(|s| s.as_str()).unwrap_or("all");
        let force = query.get("refresh").map(|s| s == "1").unwrap_or(false);
        let offset: usize = query.get("offset").and_then(|s| s.parse().ok()).unwrap_or(0);
        let limit: usize = query.get("limit").and_then(|s| s.parse().ok()).unwrap_or(18);

        let all_items = get_gallery_cached(&state, force);
        let filtered: Vec<&MediaItem> = all_items
            .iter()
            .filter(|i| album == "all" || i.album == album || (album == "videos" && i.is_video))
            .collect();

        let total = filtered.len();
        let page: Vec<&MediaItem> = filtered.into_iter().skip(offset).take(limit).collect();
        let has_more = offset + page.len() < total;

        send_json(
            &stream,
            200,
            &json!({
                "items": page,
                "total": total,
                "offset": offset,
                "hasMore": has_more
            }),
        );
        return;
    }

    if pathname == "/api/thumb" && method == "GET" {
        let target = match query.get("path") {
            Some(p) => p,
            None => {
                send_json(&stream, 404, &json!({"error": "Missing path"}));
                return;
            }
        };

        if let Ok(cache) = state.thumb_cache.read() {
            if let Some(bytes) = cache.get(target) {
                let mime = if target.to_ascii_lowercase().ends_with(".png") {
                    "image/png"
                } else if target.to_ascii_lowercase().ends_with(".webp") {
                    "image/webp"
                } else {
                    "image/jpeg"
                };
                send_bytes(&stream, 200, mime, "public, max-age=86400, immutable", bytes);
                return;
            }
        }

        if let Some(thumb) = extract_exif_thumbnail(target) {
            let arc = Arc::new(thumb);
            if let Ok(mut cache) = state.thumb_cache.write() {
                if cache.len() < 400 {
                    cache.insert(target.clone(), arc.clone());
                }
            }
            send_bytes(&stream, 200, "image/jpeg", "public, max-age=86400, immutable", &arc);
            return;
        }

        serve_file_stream(&stream, target, range_header.as_deref(), "public, max-age=86400, immutable");
        return;
    }

    if pathname == "/api/browse" && method == "GET" {
        let dir = query.get("dir").map(|s| s.as_str()).unwrap_or(&state.cfg.storage_dir);
        let data = browse_dir(&state.cfg, dir);
        send_json(&stream, 200, &data);
        return;
    }

    if pathname == "/api/fs-raw" && method == "GET" {
        if let Some(target) = query.get("path") {
            serve_file_stream(&stream, target, range_header.as_deref(), "public, max-age=3600");
        } else {
            send_json(&stream, 404, &json!({"error": "Not found"}));
        }
        return;
    }

    if pathname == "/api/camera-capture" && method == "POST" {
        let mut body = vec![0u8; content_length];
        if reader.read_exact(&mut body).is_ok() {
            if let Ok(val) = serde_json::from_slice::<Value>(&body) {
                if let Some(b64_url) = val.get("imageBase64").and_then(|v| v.as_str()) {
                    if let Some((_, b64_data)) = b64_url.split_once(";base64,") {
                        if let Ok(decoded) = BASE64.decode(b64_data) {
                            let filename = format!("camera_{}.jpg", now_ms());
                            let full_path = format!("{}/uploads/{}", state.cfg.app_dir, filename);
                            let _ = fs::write(&full_path, &decoded);
                            if let Ok(mut g) = state.gallery.write() {
                                g.1 = 0;
                            }
                            let enc = url_encode(&full_path);
                            send_json(
                                &stream,
                                200,
                                &json!({
                                    "file": {
                                        "originalName": filename,
                                        "path": full_path,
                                        "size": decoded.len(),
                                        "type": "image",
                                        "url": format!("/api/fs-raw?path={}", enc),
                                        "thumbUrl": format!("/api/thumb?path={}", enc)
                                    }
                                }),
                            );
                            return;
                        }
                    }
                }
            }
        }
        send_json(&stream, 400, &json!({"error": "Invalid capture payload"}));
        return;
    }

    if pathname.starts_with("/api/sessions/") && method == "GET" {
        let parts: Vec<&str> = pathname.split('/').filter(|s| !s.is_empty()).collect();
        if parts.len() >= 3 {
            let s_id = parts[2];
            if parts.get(3) == Some(&"artifact") {
                if let Some(fname) = query.get("file") {
                    let safe_name = Path::new(fname)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    let fpath = format!("{}/{}/{}", state.cfg.brain_dir, s_id, safe_name);
                    serve_file_stream(&stream, &fpath, None, "no-store");
                    return;
                }
            }
            if let Some(details) = get_session_details(&state.cfg, s_id) {
                send_json(&stream, 200, &details);
            } else {
                send_json(&stream, 404, &json!({"error": "Session not found"}));
            }
            return;
        }
    }

    if pathname == "/api/chat" && method == "POST" {
        let mut body = vec![0u8; content_length];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        let data: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
        let conv_id = data.get("conversationId").and_then(|v| v.as_str()).unwrap_or("");
        let model = data.get("model").and_then(|v| v.as_str()).unwrap_or("");
        let message = data.get("message").and_then(|v| v.as_str()).unwrap_or("");
        let attachments = data.get("attachments").and_then(|v| v.as_array());

        let mut prompt_parts = Vec::new();
        if let Some(att_list) = attachments {
            for a in att_list {
                if let Some(p) = a.get("path").and_then(|v| v.as_str()) {
                    let orig = a
                        .get("originalName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("arquivo");
                    prompt_parts.push(format!(
                        "[Arquivo anexado pelo usuário em: {} (nome original: {}). Use read_file ou ferramentas apropriadas para analisá-lo]",
                        p, orig
                    ));
                }
            }
        }
        if !message.is_empty() {
            prompt_parts.push(message.to_string());
        }
        let prompt_text = prompt_parts.join("\n\n");

        let sse_header = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-cache, no-transform\r\nConnection: keep-alive\r\nAccess-Control-Allow-Origin: *\r\n\r\n";
        if stream.write_all(sse_header.as_bytes()).is_err() {
            return;
        }
        let _ = stream.flush();

        let prefix = std::env::var("PREFIX").unwrap_or_else(|_| format!("{}/usr", state.cfg.app_dir));
        let path = std::env::var("PATH").unwrap_or_default();
        let ld_path = std::env::var("LD_LIBRARY_PATH").unwrap_or_default();
        let tmp_dir = std::env::var("TMPDIR").unwrap_or_else(|_| format!("{}/tmp", prefix));
        let shell_bin = std::env::var("SHELL").unwrap_or_else(|_| format!("{}/bin/bash", prefix));

        let mut cmd = Command::new(&state.cfg.agy_bin);
        cmd.env("PREFIX", &prefix)
            .env("HOME", &state.cfg.home_dir)
            .env("PATH", format!("{}/bin:{}:/system/bin:/system/xbin", prefix, path))
            .env("LD_LIBRARY_PATH", format!("{}/lib:{}:/system/lib64", prefix, ld_path))
            .env("TMPDIR", &tmp_dir)
            .env("SHELL", &shell_bin)
            .arg("--dangerously-skip-permissions")
            .arg("--output-format")
            .arg("stream-json");

        if !conv_id.is_empty() && Path::new(&state.cfg.brain_dir).join(conv_id).exists() {
            cmd.arg("--conversation").arg(conv_id);
        }
        if !model.is_empty() {
            cmd.arg("--model").arg(model);
        }
        cmd.arg("-p")
            .arg(&prompt_text)
            .current_dir(&state.cfg.home_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        if let Ok(mut child) = cmd.spawn() {
            if let Some(stdout) = child.stdout.take() {
                let out_reader = BufReader::new(stdout);
                for line in out_reader.lines().flatten() {
                    let trimmed = line.trim();
                    if trimmed.starts_with('{') {
                        let chunk = format!("data: {}\n\n", trimmed);
                        if stream.write_all(chunk.as_bytes()).is_err() {
                            let _ = child.kill();
                            break;
                        }
                        let _ = stream.flush();
                    }
                }
            }
            let status = child.wait().ok().and_then(|s| s.code()).unwrap_or(0);
            let done_msg = format!("data: {{\"event\":\"done\",\"code\":{}}}\n\n", status);
            let _ = stream.write_all(done_msg.as_bytes());
            let _ = stream.flush();
        } else {
            let err_msg = "data: {\"event\":\"error\",\"message\":\"Failed to spawn agy\"}\n\n";
            let _ = stream.write_all(err_msg.as_bytes());
        }
        return;
    }

    let rel_path = if pathname == "/" {
        "/index.html"
    } else {
        pathname
    };
    let full_static = format!("{}/public{}", state.cfg.app_dir, rel_path);
    if Path::new(&full_static).is_file() {
        serve_file_stream(&stream, &full_static, None, "no-store");
    } else {
        let index_static = format!("{}/public/index.html", state.cfg.app_dir);
        serve_file_stream(&stream, &index_static, None, "no-store");
    }
}

fn main() {
    let cfg = detect_environment();
    let _ = fs::create_dir_all(format!("{}/uploads", cfg.app_dir));

    println!(
        "Antigravity Rust Server [{} {} | Android {} (SDK {})] on http://0.0.0.0:{}",
        cfg.device_brand, cfg.device_model, cfg.android_release, cfg.sdk_version, PORT
    );

    let state = Arc::new(AppState {
        cfg,
        gallery: RwLock::new((Vec::new(), 0)),
        models: RwLock::new(Vec::new()),
        thumb_cache: RwLock::new(HashMap::new()),
        adb_mdns: RwLock::new(AdbMdnsCache::default()),
    });

    {
        let s1 = state.clone();
        thread::spawn(move || {
            let _ = get_gallery_cached(&s1, true);
        });
        let s2 = state.clone();
        thread::spawn(move || {
            let _ = get_models_cached(&s2);
        });
        let s3 = state.clone();
        thread::spawn(move || loop {
            let _ = discover_adb_mdns(&s3);
            thread::sleep(Duration::from_millis(1000));
        });
        let s4 = state.clone();
        thread::spawn(move || {
            if let Some(msock) = bind_mdns_multicast_5353() {
                let mut buf = [0u8; 1500];
                loop {
                    if let Ok((n, src)) = msock.recv_from(&mut buf) {
                        let mut cached = s4
                            .adb_mdns
                            .read()
                            .map(|g| g.clone())
                            .unwrap_or_default();
                        parse_mdns_packet(&buf[..n], src.ip().to_string(), &mut cached);
                        if let Ok(mut w) = s4.adb_mdns.write() {
                            if !cached.wifi_ip.is_empty() {
                                w.wifi_ip = cached.wifi_ip;
                            }
                            if cached.connect_port > 0 {
                                w.connect_port = cached.connect_port;
                            }
                            if cached.pair_port > 0 {
                                w.pair_port = cached.pair_port;
                            }
                        }
                    }
                }
            }
        });
    }

    let listener = {
        let mut attempts = 0;
        loop {
            match TcpListener::bind(("0.0.0.0", PORT)) {
                Ok(l) => break l,
                Err(e) => {
                    attempts += 1;
                    if attempts > 30 {
                        eprintln!("Failed to bind port {}: {:?}", PORT, e);
                        panic!("Failed to bind port 3000 after retries: {:?}", e);
                    }
                    thread::sleep(Duration::from_millis(250));
                }
            }
        }
    };

    for stream in listener.incoming().flatten() {
        let st = state.clone();
        thread::spawn(move || {
            handle_client(stream, st);
        });
    }
}
