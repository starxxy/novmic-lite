// Copyright © 2026 9hao.maker. See LICENSE.txt.
use crate::{
    input::Delivery,
    log,
    network::{self, NetworkAddress},
};
use axum::{
    Router,
    extract::{
        ConnectInfo, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::{
    collections::{HashMap, HashSet},
    net::{Ipv4Addr, SocketAddr},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{
    net::TcpListener,
    time::{sleep, timeout},
};
pub const APK: &str = "novmic-Lite-android-v3.0.4.apk";
pub const PORT: u16 = 9757;
#[derive(Default)]
pub struct Hub {
    pub os: &'static str,
    pub apk: std::path::PathBuf,
    pub pin: String,
    pub name: String,
    pub ips: Mutex<Vec<Ipv4Addr>>,
    pub networks: Mutex<Vec<NetworkAddress>>,
    pub online: AtomicUsize,
    delivery: Mutex<Delivery>,
}
impl Hub {
    pub fn new(pin: String, name: String, os: &'static str, apk: std::path::PathBuf) -> Self {
        Self {
            pin,
            name,
            os,
            apk,
            ..Self::default()
        }
    }
    pub fn payload(&self, ip: Ipv4Addr, ips: &[Ipv4Addr]) -> String {
        json!({"v":1,"type":"novmic_lite","ip":ip,"ips":ips,"device_id":self.pin,"port":PORT,"os":self.os,"name":self.name}).to_string()
    }
}
fn mac(key: &str, msg: &str) -> Hmac<Sha256> {
    let mut h = Hmac::new_from_slice(key.as_bytes()).unwrap();
    h.update(msg.as_bytes());
    h
}
async fn read(ws: &mut WebSocket) -> Option<Value> {
    loop {
        match ws.recv().await?.ok()? {
            Message::Text(s) => return serde_json::from_str(&s).ok(),
            Message::Ping(_) | Message::Pong(_) => continue,
            _ => return None,
        }
    }
}
async fn send(ws: &mut WebSocket, v: Value) -> Option<()> {
    timeout(
        Duration::from_secs(8),
        ws.send(Message::Text(v.to_string().into())),
    )
    .await
    .ok()?
    .ok()
}
struct Session(Arc<Hub>);
impl Drop for Session {
    fn drop(&mut self) {
        self.0.online.fetch_sub(1, Ordering::Relaxed);
    }
}
async fn talk(mut ws: WebSocket, h: Arc<Hub>, peer: SocketAddr) -> Option<()> {
    let nonce = hex::encode(rand::random::<[u8; 32]>());
    if send(&mut ws, json!({"type":"challenge","nonce":nonce}))
        .await
        .is_none()
    {
        log::warn("pair", &format!("peer={peer} challenge send failed"));
        return None;
    }
    let a = match timeout(Duration::from_secs(6), read(&mut ws)).await {
        Ok(Some(value)) => value,
        Ok(None) => {
            log::warn("pair", &format!("peer={peer} closed before pair request"));
            return None;
        }
        Err(_) => {
            log::warn("pair", &format!("peer={peer} pair request timeout"));
            return None;
        }
    };
    let Some(challenge) = a["client_nonce"].as_str() else {
        log::warn("pair", &format!("peer={peer} missing client nonce"));
        return None;
    };
    if a["type"] != "pair" || challenge.len() != 32 {
        log::warn("pair", &format!("peer={peer} invalid pair request"));
        return None;
    }
    let Some(proof) = a["proof"].as_str().and_then(|value| hex::decode(value).ok()) else {
        log::warn("pair", &format!("peer={peer} invalid pair proof"));
        return None;
    };
    if mac(&h.pin, &format!("phone:{nonce}"))
        .verify_slice(&proof)
        .is_err()
    {
        log::warn("pair", &format!("peer={peer} pair code verification failed"));
        return None;
    }
    let proof = hex::encode(
        mac(&h.pin, &format!("pc:{challenge}"))
            .finalize()
            .into_bytes(),
    );
    if send(&mut ws, json!({"type":"connected","name":h.name,"os":h.os,"sync_enabled":true,"text_receipts":true,"proof":proof})).await.is_none() {
        log::warn("pair", &format!("peer={peer} connected reply failed"));
        return None;
    }
    let online = h.online.fetch_add(1, Ordering::Relaxed) + 1;
    log::info(
        "pair",
        &format!("peer={peer} authenticated; online={online}"),
    );
    let _session = Session(h.clone());
    loop {
        let Some(data) = read(&mut ws).await else {
            log::info("connection", &format!("peer={peer} disconnected"));
            return None;
        };
        if !data.is_object() {
            log::warn("connection", &format!("peer={peer} invalid message"));
            return None;
        }
        let kind = match data["type"].as_str() {
            Some("ping") => "ping",
            Some("press_enter") => "press_enter",
            Some("input_delete") => "input_delete",
            Some("text") => "text",
            _ => "other",
        };
        let mode = match data["send_mode"].as_str() {
            Some("shadow") => "shadow",
            Some("sync") => "sync",
            Some("submit") => "submit",
            Some("commit") => "commit",
            _ => "",
        };
        let reply = h.delivery.lock().unwrap().handle(data);
        if reply["type"] == "ack" && reply["success"] == false {
            log::warn(
                "delivery",
                &format!("peer={peer} type={kind} mode={mode} success=false"),
            );
        } else if reply["type"] == "error" {
            log::warn("delivery", &format!("peer={peer} type={kind} rejected"));
        }
        if send(&mut ws, reply).await.is_none() {
            log::warn("connection", &format!("peer={peer} reply send failed"));
            return None;
        }
    }
}
fn private(a: SocketAddr) -> bool {
    matches!(a,std::net::SocketAddr::V4(v) if v.ip().is_private())
}
async fn connect(
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    State(h): State<Arc<Hub>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if !private(peer) {
        log::warn("connection", &format!("rejected peer={peer} reason=non-private"));
        return StatusCode::FORBIDDEN.into_response();
    }
    if headers.contains_key("origin") {
        log::warn("connection", &format!("rejected peer={peer} reason=origin-header"));
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.max_message_size(131072)
        .max_frame_size(131072)
        .on_upgrade(move |s| async move {
            talk(s, h, peer).await;
        })
}
async fn download(
    State(h): State<Arc<Hub>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !private(peer) {
        log::warn("download", &format!("rejected peer={peer} reason=non-private"));
        return StatusCode::FORBIDDEN.into_response();
    }
    if headers.contains_key("upgrade") {
        log::warn("download", &format!("rejected peer={peer} reason=upgrade-header"));
        return StatusCode::FORBIDDEN.into_response();
    }
    match tokio::fs::read(&h.apk).await {
        Ok(bytes) => (
            [
                ("content-type", "application/vnd.android.package-archive"),
                (
                    "content-disposition",
                    "attachment; filename=\"novmic-Lite-android-v3.0.4.apk\"",
                ),
                ("cache-control", "no-store"),
                ("x-content-type-options", "nosniff"),
            ],
            bytes,
        )
            .into_response(),
        Err(error) => {
            log::warn("download", &format!("APK unavailable: {}", error.kind()));
            StatusCode::NOT_FOUND.into_response()
        }
    }
}
pub async fn serve(h: Arc<Hub>) {
    let router = Router::new()
        .route("/", get(connect))
        .route(&format!("/{APK}"), get(download))
        .with_state(h.clone());
    let mut tasks = HashMap::<Ipv4Addr, tokio::task::JoinHandle<()>>::new();
    let mut last_ips: Option<Vec<Ipv4Addr>> = None;
    let mut bind_failed = HashSet::<Ipv4Addr>::new();
    loop {
        let mut networks = network::list();
        let mut ips: Vec<_> = networks.iter().map(|network| network.ip).collect();
        bind_failed.retain(|ip| ips.contains(ip));
        tasks.retain(|ip, t| {
            if !ips.contains(ip) {
                t.abort();
                false
            } else {
                !t.is_finished()
            }
        });
        for ip in ips.iter().copied() {
            if let std::collections::hash_map::Entry::Vacant(e) = tasks.entry(ip) {
                match TcpListener::bind((ip, PORT)).await {
                    Ok(listener) => {
                        bind_failed.remove(&ip);
                        let app = router
                            .clone()
                            .into_make_service_with_connect_info::<SocketAddr>();
                        e.insert(tokio::spawn(async move {
                            let _ = axum::serve(listener, app).await;
                        }));
                    }
                    Err(error) => {
                        if bind_failed.insert(ip) {
                            log::warn(
                                "server",
                                &format!("bind {ip}:{PORT} failed: {}", error.kind()),
                            );
                        }
                    }
                }
            }
        }
        ips.retain(|ip| tasks.contains_key(ip));
        if last_ips.as_deref() != Some(ips.as_slice()) {
            if ips.is_empty() {
                log::warn("server", "no private LAN IPv4 address available");
            } else {
                let addresses = ips
                    .iter()
                    .map(|ip| format!("{ip}:{PORT}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                log::info("server", &format!("listening on {addresses}"));
            }
            last_ips = Some(ips.clone());
        }
        networks.retain(|network| ips.contains(&network.ip));
        *h.networks.lock().unwrap() = networks;
        *h.ips.lock().unwrap() = ips;
        sleep(Duration::from_secs(2)).await;
    }
}
#[test]
fn scope() {
    assert!(private("172.16.1.2:1".parse().unwrap()));
    assert!(!private("172.32.1.2:1".parse().unwrap()));
    assert!(!private("127.0.0.1:1".parse().unwrap()));
}
