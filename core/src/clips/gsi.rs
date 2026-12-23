use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use config::ClipsConfig;
use serde::{Deserialize, Serialize};

use crate::binds::resolve_cs2_cfg_dir;
use crate::clips::weapons::{normalize_weapon_id, weapon_matches_filter};
use crate::clips::ClipError;

pub const GSI_CFG_FILENAME: &str = "gamestate_integration_counterrush.cfg";
const MAX_HTTP_HEADER_BYTES: usize = 16 * 1024;
const MAX_HTTP_BODY_BYTES: usize = 512 * 1024;

pub fn render_gsi_cfg(config: &ClipsConfig) -> String {
    let uri = config.gsi_uri();
    let auth_block = match config
        .gsi_auth_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(token) => format!("\n\t\"auth\"\n\t{{\n\t\t\"token\" \"{token}\"\n\t}}\n"),
        None => String::new(),
    };

    format!(
        r#"// Copie este arquivo para a pasta game/csgo/cfg do Counter-Strike 2.
// Exemplo padrao: C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive\game\csgo\cfg\{GSI_CFG_FILENAME}
"CounterRush Clips Integration"
{{
	"uri" "{uri}"
	"timeout" "5.0"
	"buffer" "0.05"
	"throttle" "0.05"
	"heartbeat" "30.0"{auth_block}
	"data"
	{{
		"provider"        "1"
		"map"             "1"
		"round"           "1"
		"player_id"       "1"
		"player_state"    "1"
		"player_weapons"  "1"
	}}
}}
"#
    )
}

pub fn install_gsi_cfg(
    config: &ClipsConfig,
    cs2_cfg_dir: Option<&Path>,
) -> Result<PathBuf, ClipError> {
    let dir = cs2_cfg_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(resolve_cs2_cfg_dir);
    std::fs::create_dir_all(&dir)?;
    let target = dir.join(GSI_CFG_FILENAME);
    let content = render_gsi_cfg(config);
    std::fs::write(&target, content)?;
    Ok(target)
}

pub fn is_gsi_cfg_installed_and_current(
    config: &ClipsConfig,
    cs2_cfg_dir: Option<&Path>,
) -> bool {
    let dir = cs2_cfg_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(resolve_cs2_cfg_dir);
    let target = dir.join(GSI_CFG_FILENAME);
    let Ok(existing) = std::fs::read_to_string(&target) else {
        return false;
    };
    let uri = config.gsi_uri();
    existing.contains(&uri) && existing.contains("\"player_weapons\"")
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GsiPayload {
    pub provider: Option<GsiProvider>,
    pub map: Option<GsiMap>,
    pub round: Option<GsiRound>,
    pub player: Option<GsiPlayer>,
    pub auth: Option<GsiAuth>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GsiProvider {
    pub steamid: Option<String>,
    pub name: Option<String>,
    pub appid: Option<u32>,
    pub timestamp: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GsiMap {
    pub name: Option<String>,
    pub mode: Option<String>,
    pub phase: Option<String>,
    pub round: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GsiRound {
    pub phase: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GsiWeapon {
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub weapon_type: Option<String>,
    pub state: Option<String>,
    pub ammo_clip: Option<u32>,
    pub ammo_clip_max: Option<u32>,
    pub ammo_reserve: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GsiPlayer {
    pub steamid: Option<String>,
    pub name: Option<String>,
    pub activity: Option<String>,
    pub team: Option<String>,
    pub state: Option<GsiPlayerState>,
    pub weapons: Option<HashMap<String, GsiWeapon>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GsiPlayerState {
    pub health: Option<u32>,
    pub round_kills: Option<u32>,
    pub round_killhs: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GsiAuth {
    pub token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KillEvent {
    pub delta_kills: u32,
    pub delta_headshots: u32,
    pub total_round_kills: u32,
    pub total_round_headshots: u32,
    pub map_name: Option<String>,
    pub round_number: Option<u32>,
    pub weapon_name: Option<String>,
    pub is_one_tap: bool,
}

#[derive(Debug, Clone)]
pub struct GsiTracker {
    current_map: Option<String>,
    current_round: Option<u32>,
    last_round_kills: u32,
    last_round_killhs: u32,
    last_active_weapon: Option<String>,
    last_active_ammo_clip: Option<u32>,
    trigger_on_kill: bool,
    trigger_on_headshot: bool,
    headshot_only: bool,
    one_tap_only: bool,
    allowed_weapons: Vec<String>,
}

impl Default for GsiTracker {
    fn default() -> Self {
        Self::new(true, true)
    }
}

fn extract_active_weapon(player: &GsiPlayer) -> (Option<String>, Option<u32>) {
    let Some(weapons) = player.weapons.as_ref() else {
        return (None, None);
    };
    let active = weapons
        .values()
        .find(|w| w.state.as_deref().is_some_and(|s| s.eq_ignore_ascii_case("active")));
    match active {
        Some(w) => (
            w.name.as_deref().map(normalize_weapon_id).filter(|s| !s.is_empty()),
            w.ammo_clip,
        ),
        None => (None, None),
    }
}

impl GsiTracker {
    pub fn new(trigger_on_kill: bool, trigger_on_headshot: bool) -> Self {
        Self {
            current_map: None,
            current_round: None,
            last_round_kills: 0,
            last_round_killhs: 0,
            last_active_weapon: None,
            last_active_ammo_clip: None,
            trigger_on_kill,
            trigger_on_headshot,
            headshot_only: !trigger_on_kill && trigger_on_headshot,
            one_tap_only: false,
            allowed_weapons: Vec::new(),
        }
    }

    pub fn from_config(config: &ClipsConfig) -> Self {
        Self {
            current_map: None,
            current_round: None,
            last_round_kills: 0,
            last_round_killhs: 0,
            last_active_weapon: None,
            last_active_ammo_clip: None,
            trigger_on_kill: config.trigger_on_kill,
            trigger_on_headshot: config.trigger_on_headshot,
            headshot_only: config.effective_headshot_only(),
            one_tap_only: config.one_tap_only,
            allowed_weapons: config
                .allowed_weapons
                .iter()
                .map(|w| normalize_weapon_id(w))
                .filter(|w| !w.is_empty())
                .collect(),
        }
    }

    pub fn update_rules_from_config(&mut self, config: &ClipsConfig) {
        self.trigger_on_kill = config.trigger_on_kill;
        self.trigger_on_headshot = config.trigger_on_headshot;
        self.headshot_only = config.effective_headshot_only();
        self.one_tap_only = config.one_tap_only;
        self.allowed_weapons = config
            .allowed_weapons
            .iter()
            .map(|w| normalize_weapon_id(w))
            .filter(|w| !w.is_empty())
            .collect();
    }

    pub fn reset(&mut self) {
        self.current_map = None;
        self.current_round = None;
        self.last_round_kills = 0;
        self.last_round_killhs = 0;
        self.last_active_weapon = None;
        self.last_active_ammo_clip = None;
    }

    pub fn process(&mut self, payload: &GsiPayload) -> Option<KillEvent> {
        let map = payload.map.as_ref();
        let map_name = map.and_then(|m| m.name.as_deref());
        let map_phase = map.and_then(|m| m.phase.as_deref());
        let map_round = map.and_then(|m| m.round);
        let round_phase = payload.round.as_ref().and_then(|r| r.phase.as_deref());

        let Some(player) = payload.player.as_ref() else {
            if map.is_none() {
                self.reset();
            }
            return None;
        };

        if player
            .activity
            .as_deref()
            .is_some_and(|a| a.eq_ignore_ascii_case("menu"))
        {
            self.reset();
            return None;
        }

        if let Some(provider_id) = payload
            .provider
            .as_ref()
            .and_then(|p| p.steamid.as_deref())
            .filter(|id| !id.is_empty())
        {
            match player.steamid.as_deref() {
                Some(player_id) if player_id == provider_id => {}
                _ => return None,
            }
        }

        let (active_weapon, active_ammo) = extract_active_weapon(player);
        let ammo_spent = match (
            self.last_active_weapon.as_deref(),
            active_weapon.as_deref(),
            self.last_active_ammo_clip,
            active_ammo,
        ) {
            (Some(prev_w), Some(curr_w), Some(prev_ammo), Some(curr_ammo))
                if prev_w == curr_w && curr_ammo <= prev_ammo =>
            {
                Some(prev_ammo - curr_ammo)
            }
            _ => None,
        };
        let update_weapon_state = |tracker: &mut Self| {
            if active_weapon.is_some() {
                tracker.last_active_weapon = active_weapon.clone();
                tracker.last_active_ammo_clip = active_ammo;
            }
        };

        let round_kills = player
            .state
            .as_ref()
            .and_then(|s| s.round_kills)
            .unwrap_or(0);
        let round_killhs = player
            .state
            .as_ref()
            .and_then(|s| s.round_killhs)
            .unwrap_or(0);

        let is_gameover = map_phase.is_some_and(|p| p.eq_ignore_ascii_case("gameover"));
        let is_freezetime = round_phase.is_some_and(|p| p.eq_ignore_ascii_case("freezetime"));

        let map_changed = match (self.current_map.as_deref(), map_name) {
            (Some(prev), Some(next)) => prev != next,
            (None, Some(_)) => true,
            _ => false,
        };

        if map_changed || is_gameover {
            self.last_round_kills = 0;
            self.last_round_killhs = 0;
            if let Some(name) = map_name {
                self.current_map = Some(name.to_string());
            }
            self.current_round = map_round;

            if is_gameover || is_freezetime {
                self.last_round_kills = round_kills;
                self.last_round_killhs = round_killhs;
                update_weapon_state(self);
                return None;
            }
        } else if is_freezetime {
            if map_round.is_some() {
                self.current_round = map_round;
            }
            self.last_round_kills = round_kills;
            self.last_round_killhs = round_killhs;
            update_weapon_state(self);
            return None;
        }

        let round_changed = match (self.current_round, map_round) {
            (Some(prev), Some(next)) => prev != next,
            (None, Some(_)) => true,
            _ => false,
        };

        if round_changed {
            self.current_round = map_round;
            self.last_round_kills = 0;
            self.last_round_killhs = 0;
        }

        if round_kills < self.last_round_kills {
            self.last_round_kills = round_kills;
            self.last_round_killhs = round_killhs;
            update_weapon_state(self);
            return None;
        }

        let delta_kills = round_kills - self.last_round_kills;
        let delta_headshots = round_killhs.saturating_sub(self.last_round_killhs);

        self.last_round_kills = round_kills;
        self.last_round_killhs = round_killhs;
        update_weapon_state(self);

        if delta_kills == 0 {
            return None;
        }

        let is_one_tap = delta_kills == 1 && delta_headshots >= 1 && ammo_spent == Some(1);

        if self.one_tap_only && !is_one_tap {
            return None;
        }

        if self.headshot_only && delta_headshots == 0 {
            return None;
        }

        if !self.headshot_only && !self.one_tap_only {
            let should_trigger = (self.trigger_on_kill && delta_kills > 0)
                || (self.trigger_on_headshot && delta_headshots > 0);
            if !should_trigger {
                return None;
            }
        }

        if !weapon_matches_filter(active_weapon.as_deref(), &self.allowed_weapons) {
            return None;
        }

        Some(KillEvent {
            delta_kills,
            delta_headshots,
            total_round_kills: round_kills,
            total_round_headshots: round_killhs,
            map_name: self.current_map.clone(),
            round_number: self.current_round,
            weapon_name: active_weapon,
            is_one_tap,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipTriggerEvent {
    pub kills: u32,
    pub headshots: u32,
    pub map_name: Option<String>,
    pub round_number: Option<u32>,
    pub weapon_name: Option<String>,
    pub is_one_tap: bool,
    pub first_kill_time: Option<SystemTime>,
    pub last_kill_time: Option<SystemTime>,
    pub reason_label: String,
}

impl ClipTriggerEvent {
    pub fn build_reason_label_with_one_tap(kills: u32, headshots: u32, is_one_tap: bool) -> String {
        if kills == 1 && is_one_tap {
            return "1tap".to_string();
        }
        Self::build_reason_label(kills, headshots)
    }

    pub fn build_reason_label(kills: u32, headshots: u32) -> String {
        if kills >= 5 {
            if headshots > 0 {
                "ace_hs".to_string()
            } else {
                "ace".to_string()
            }
        } else if kills > 1 {
            if headshots > 0 {
                format!("{kills}k_hs")
            } else {
                format!("{kills}k")
            }
        } else if headshots > 0 {
            "headshot".to_string()
        } else {
            "kill".to_string()
        }
    }
}

#[derive(Debug, Clone)]
struct PendingClip {
    kills: u32,
    headshots: u32,
    map_name: Option<String>,
    round_number: Option<u32>,
    weapon_name: Option<String>,
    is_one_tap: bool,
    first_kill_at: Instant,
    last_kill_at: Instant,
    first_kill_time: SystemTime,
    last_kill_time: SystemTime,
    flush_at: Instant,
}

impl PendingClip {
    fn from_event(
        event: KillEvent,
        now: Instant,
        wall_now: SystemTime,
        post_kill_delay: Duration,
    ) -> Self {
        Self {
            kills: event.delta_kills,
            headshots: event.delta_headshots,
            map_name: event.map_name,
            round_number: event.round_number,
            weapon_name: event.weapon_name,
            is_one_tap: event.is_one_tap,
            first_kill_at: now,
            last_kill_at: now,
            first_kill_time: wall_now,
            last_kill_time: wall_now,
            flush_at: now + post_kill_delay,
        }
    }

    fn into_trigger(self) -> ClipTriggerEvent {
        let reason_label =
            ClipTriggerEvent::build_reason_label_with_one_tap(self.kills, self.headshots, self.is_one_tap);
        ClipTriggerEvent {
            kills: self.kills,
            headshots: self.headshots,
            map_name: self.map_name,
            round_number: self.round_number,
            weapon_name: self.weapon_name,
            is_one_tap: self.is_one_tap,
            first_kill_time: Some(self.first_kill_time),
            last_kill_time: Some(self.last_kill_time),
            reason_label,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MultiKillAggregator {
    post_kill_delay: Duration,
    multi_kill_window: Duration,
    min_kills_per_clip: u32,
    pending: Option<PendingClip>,
}

impl MultiKillAggregator {
    pub fn new(post_kill_delay: Duration, multi_kill_window: Duration) -> Self {
        Self::with_min_kills(post_kill_delay, multi_kill_window, 1)
    }

    pub fn with_min_kills(
        post_kill_delay: Duration,
        multi_kill_window: Duration,
        min_kills_per_clip: u32,
    ) -> Self {
        Self {
            post_kill_delay,
            multi_kill_window,
            min_kills_per_clip: min_kills_per_clip.max(1),
            pending: None,
        }
    }

    fn finalize_pending(&self, pending: PendingClip) -> Option<ClipTriggerEvent> {
        if pending.kills < self.min_kills_per_clip {
            return None;
        }
        Some(pending.into_trigger())
    }

    pub fn on_kill(&mut self, event: KillEvent, now: Instant) -> Option<ClipTriggerEvent> {
        self.on_kill_at(event, now, SystemTime::now())
    }

    pub fn on_kill_at(
        &mut self,
        event: KillEvent,
        now: Instant,
        wall_now: SystemTime,
    ) -> Option<ClipTriggerEvent> {
        let Some(mut pending) = self.pending.take() else {
            self.pending = Some(PendingClip::from_event(
                event,
                now,
                wall_now,
                self.post_kill_delay,
            ));
            return None;
        };

        let within_delay = now <= pending.flush_at;
        let within_window = self.multi_kill_window > Duration::ZERO
            && now.saturating_duration_since(pending.first_kill_at) <= self.multi_kill_window;

        if within_delay && within_window {
            pending.kills = pending.kills.saturating_add(event.delta_kills);
            pending.headshots = pending.headshots.saturating_add(event.delta_headshots);
            if event.map_name.is_some() {
                pending.map_name = event.map_name;
            }
            if event.round_number.is_some() {
                pending.round_number = event.round_number;
            }
            if event.weapon_name.is_some() {
                pending.weapon_name = event.weapon_name;
            }
            pending.is_one_tap = pending.is_one_tap && event.is_one_tap;
            pending.last_kill_at = now;
            pending.last_kill_time = wall_now;
            pending.flush_at = now + self.post_kill_delay;
            self.pending = Some(pending);
            return None;
        }

        self.pending = Some(PendingClip::from_event(
            event,
            now,
            wall_now,
            self.post_kill_delay,
        ));
        self.finalize_pending(pending)
    }

    pub fn poll_ready(&mut self, now: Instant) -> Option<ClipTriggerEvent> {
        if self.pending.as_ref().is_some_and(|p| p.flush_at <= now) {
            let pending = self.pending.take()?;
            return self.finalize_pending(pending);
        }
        None
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.pending.as_ref().map(|p| p.flush_at)
    }

    pub fn update_timing(&mut self, post_kill_delay: Duration, multi_kill_window: Duration, min_kills: u32) {
        self.post_kill_delay = post_kill_delay;
        self.multi_kill_window = multi_kill_window;
        self.min_kills_per_clip = min_kills.max(1);
    }

    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn last_kill_at(&self) -> Option<Instant> {
        self.pending.as_ref().map(|p| p.last_kill_at)
    }
}

pub struct GsiHttpServer {
    bound_addr: SocketAddr,
    running: Arc<AtomicBool>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl GsiHttpServer {
    pub fn start(
        host: &str,
        port: u16,
        endpoint_path: String,
        auth_token: Option<String>,
        tx: mpsc::Sender<GsiPayload>,
    ) -> Result<Self, ClipError> {
        let listener = TcpListener::bind((host, port))
            .map_err(|e| ClipError::GsiServer(format!("Falha ao abrir {host}:{port}: {e}")))?;
        let bound_addr = listener
            .local_addr()
            .map_err(|e| ClipError::GsiServer(format!("Falha ao ler endereço local: {e}")))?;

        let running = Arc::new(AtomicBool::new(true));
        let running_ref = Arc::clone(&running);
        let expected_path = if endpoint_path.starts_with('/') {
            endpoint_path
        } else {
            format!("/{endpoint_path}")
        };
        let expected_token = auth_token.filter(|t| !t.trim().is_empty());

        let handle = std::thread::Builder::new()
            .name("counterrush-gsi-http".into())
            .spawn(move || {
                for incoming in listener.incoming() {
                    if !running_ref.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(stream) = incoming else {
                        continue;
                    };
                    let _ = handle_http_connection(
                        stream,
                        &expected_path,
                        expected_token.as_deref(),
                        &tx,
                    );
                }
            })
            .map_err(|e| ClipError::GsiServer(format!("Falha ao iniciar thread GSI: {e}")))?;

        Ok(Self {
            bound_addr,
            running,
            handle: Mutex::new(Some(handle)),
        })
    }

    pub fn bound_addr(&self) -> SocketAddr {
        self.bound_addr
    }

    pub fn stop(&self) {
        if !self.running.swap(false, Ordering::SeqCst) {
            return;
        }
        let wake_addr = match self.bound_addr.ip() {
            IpAddr::V4(ip) if ip.is_unspecified() => {
                SocketAddr::from(([127, 0, 0, 1], self.bound_addr.port()))
            }
            IpAddr::V6(ip) if ip.is_unspecified() => {
                SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 1], self.bound_addr.port()))
            }
            _ => self.bound_addr,
        };
        let _ = TcpStream::connect_timeout(&wake_addr, Duration::from_millis(250));
        if let Ok(mut guard) = self.handle.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
    }
}

impl Drop for GsiHttpServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn write_http_response(stream: &mut TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

fn read_chunked_body<R: BufRead>(reader: &mut R) -> Result<Vec<u8>, &'static str> {
    let mut body = Vec::new();
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|_| "read_error")?;
        if n == 0 {
            return Err("unexpected_eof");
        }
        let size_hex = line
            .trim()
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        let chunk_size = usize::from_str_radix(size_hex, 16).map_err(|_| "invalid_chunk")?;
        if chunk_size == 0 {
            loop {
                line.clear();
                let trailer_n = reader.read_line(&mut line).map_err(|_| "read_error")?;
                if trailer_n == 0 || line == "\r\n" || line == "\n" {
                    break;
                }
            }
            break;
        }
        if body.len().saturating_add(chunk_size) > MAX_HTTP_BODY_BYTES {
            return Err("payload_too_large");
        }
        let mut chunk = vec![0u8; chunk_size];
        reader.read_exact(&mut chunk).map_err(|_| "unexpected_eof")?;
        body.extend_from_slice(&chunk);

        let mut crlf = [0u8; 2];
        if reader.read_exact(&mut crlf).is_err() {
            return Err("unexpected_eof");
        }
    }
    Ok(body)
}

fn handle_http_connection(
    stream: TcpStream,
    expected_path: &str,
    expected_token: Option<&str>,
    tx: &mpsc::Sender<GsiPayload>,
) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);

    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    let mut total_header_bytes = request_line.len();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("");
    let path = raw_target.split('?').next().unwrap_or("");

    let mut content_length: Option<usize> = None;
    let mut is_chunked = false;
    let mut expect_continue = false;

    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        total_header_bytes = total_header_bytes.saturating_add(n);
        if total_header_bytes > MAX_HTTP_HEADER_BYTES {
            return write_http_response(&mut writer, "431 Request Header Fields Too Large", "headers too large");
        }
        if let Some((name, value)) = line.split_once(':') {
            let name_lower = name.trim().to_ascii_lowercase();
            let value_trim = value.trim();
            match name_lower.as_str() {
                "content-length" => {
                    content_length = value_trim.parse::<usize>().ok();
                }
                "transfer-encoding" => {
                    if value_trim.to_ascii_lowercase().contains("chunked") {
                        is_chunked = true;
                    }
                }
                "expect" => {
                    if value_trim.eq_ignore_ascii_case("100-continue") {
                        expect_continue = true;
                    }
                }
                _ => {}
            }
        }
    }

    if !method.eq_ignore_ascii_case("POST") {
        return write_http_response(&mut writer, "405 Method Not Allowed", "only POST is supported");
    }

    if path != expected_path {
        return write_http_response(&mut writer, "404 Not Found", "endpoint not found");
    }

    if expect_continue {
        writer.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        writer.flush()?;
    }

    let body = if is_chunked {
        match read_chunked_body(&mut reader) {
            Ok(b) => b,
            Err("payload_too_large") => {
                return write_http_response(&mut writer, "413 Payload Too Large", "body too large");
            }
            Err(_) => {
                return write_http_response(&mut writer, "400 Bad Request", "invalid chunked body");
            }
        }
    } else {
        let len = content_length.unwrap_or(0);
        if len > MAX_HTTP_BODY_BYTES {
            return write_http_response(&mut writer, "413 Payload Too Large", "body too large");
        }
        let mut buf = vec![0u8; len];
        if len > 0 && reader.read_exact(&mut buf).is_err() {
            return write_http_response(&mut writer, "400 Bad Request", "incomplete body");
        }
        buf
    };

    let payload: GsiPayload = match serde_json::from_slice(&body) {
        Ok(p) => p,
        Err(err) => {
            return write_http_response(
                &mut writer,
                "400 Bad Request",
                &format!("invalid json: {err}"),
            );
        }
    };

    if let Some(required_token) = expected_token {
        let provided = payload.auth.as_ref().and_then(|a| a.token.as_deref());
        if provided != Some(required_token) {
            return write_http_response(&mut writer, "401 Unauthorized", "invalid auth token");
        }
    }

    let _ = tx.send(payload);
    write_http_response(&mut writer, "200 OK", "ok")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_payload(
        provider_id: &str,
        player_id: &str,
        activity: &str,
        map_name: &str,
        map_phase: &str,
        round: u32,
        round_phase: &str,
        kills: u32,
        killhs: u32,
    ) -> GsiPayload {
        GsiPayload {
            provider: Some(GsiProvider {
                steamid: Some(provider_id.to_string()),
                appid: Some(730),
                ..Default::default()
            }),
            map: Some(GsiMap {
                name: Some(map_name.to_string()),
                phase: Some(map_phase.to_string()),
                round: Some(round),
                ..Default::default()
            }),
            round: Some(GsiRound {
                phase: Some(round_phase.to_string()),
            }),
            player: Some(GsiPlayer {
                steamid: Some(player_id.to_string()),
                activity: Some(activity.to_string()),
                state: Some(GsiPlayerState {
                    health: Some(100),
                    round_kills: Some(kills),
                    round_killhs: Some(killhs),
                }),
                weapons: None,
                ..Default::default()
            }),
            auth: None,
        }
    }

    fn with_active_weapon(mut payload: GsiPayload, name: &str, ammo_clip: u32) -> GsiPayload {
        let mut weapons = HashMap::new();
        weapons.insert(
            "weapon_1".to_string(),
            GsiWeapon {
                name: Some(name.to_string()),
                weapon_type: Some("Rifle".to_string()),
                state: Some("active".to_string()),
                ammo_clip: Some(ammo_clip),
                ammo_clip_max: Some(30),
                ammo_reserve: Some(90),
            },
        );
        if let Some(player) = payload.player.as_mut() {
            player.weapons = Some(weapons);
        }
        payload
    }

    fn send_raw_http(addr: SocketAddr, request: &[u8]) -> String {
        let mut stream = TcpStream::connect(addr).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        stream.write_all(request).unwrap();
        stream.flush().unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    #[test]
    fn test_render_gsi_cfg_with_and_without_auth() {
        let mut cfg = ClipsConfig::default();
        let rendered = render_gsi_cfg(&cfg);
        assert!(rendered.contains("\"uri\" \"http://127.0.0.1:3000/gsi\""));
        assert!(rendered.contains("\"player_state\"    \"1\""));
        assert!(rendered.contains("\"player_weapons\"  \"1\""));
        assert!(!rendered.contains("\"auth\""));

        cfg.gsi_port = 4321;
        cfg.gsi_auth_token = Some("my-token".to_string());
        let rendered_auth = render_gsi_cfg(&cfg);
        assert!(rendered_auth.contains("\"uri\" \"http://127.0.0.1:4321/gsi\""));
        assert!(rendered_auth.contains("\"token\" \"my-token\""));
    }

    #[test]
    fn test_gsi_tracker_kill_headshot_and_spectator_ignored() {
        let mut tracker = GsiTracker::new(true, true);

        let initial = make_payload("76561198000000001", "76561198000000001", "playing", "de_mirage", "live", 1, "live", 0, 0);
        assert!(tracker.process(&initial).is_none());

        let body_kill = make_payload("76561198000000001", "76561198000000001", "playing", "de_mirage", "live", 1, "live", 1, 0);
        let evt1 = tracker.process(&body_kill).expect("Deveria detectar kill simples");
        assert_eq!(evt1.delta_kills, 1);
        assert_eq!(evt1.delta_headshots, 0);
        assert_eq!(evt1.map_name.as_deref(), Some("de_mirage"));
        assert_eq!(evt1.round_number, Some(1));

        // Espectando outro jogador com 4 kills não deve disparar nem sujar o contador do usuário
        let spectate = make_payload("76561198000000001", "76561198999999999", "playing", "de_mirage", "live", 1, "live", 4, 3);
        assert!(tracker.process(&spectate).is_none());

        let hs_kill = make_payload("76561198000000001", "76561198000000001", "playing", "de_mirage", "live", 1, "live", 2, 1);
        let evt2 = tracker.process(&hs_kill).expect("Deveria detectar headshot após voltar do espectador");
        assert_eq!(evt2.delta_kills, 1);
        assert_eq!(evt2.delta_headshots, 1);
        assert_eq!(evt2.total_round_kills, 2);
        assert_eq!(evt2.total_round_headshots, 1);
    }

    #[test]
    fn test_gsi_tracker_one_tap_and_weapon_filter() {
        let mut cfg = ClipsConfig::default();
        cfg.one_tap_only = true;
        cfg.allowed_weapons = vec!["weapon_ak47".to_string(), "weapon_deagle".to_string()];
        let mut tracker = GsiTracker::from_config(&cfg);

        // Spray com AK-47 (5 balas gastas + HS) não é One Tap
        let start = with_active_weapon(
            make_payload("77", "77", "playing", "de_mirage", "live", 2, "live", 0, 0),
            "weapon_ak47",
            30,
        );
        assert!(tracker.process(&start).is_none());
        let spray_hs = with_active_weapon(
            make_payload("77", "77", "playing", "de_mirage", "live", 2, "live", 1, 1),
            "weapon_ak47",
            25,
        );
        assert!(tracker.process(&spray_hs).is_none());

        // 1 bala gasta + HS com AK-47 é One Tap
        let tap_hs = with_active_weapon(
            make_payload("77", "77", "playing", "de_mirage", "live", 2, "live", 2, 2),
            "weapon_ak47",
            24,
        );
        let evt = tracker.process(&tap_hs).expect("Deveria detectar One Tap de AK-47");
        assert!(evt.is_one_tap);
        assert_eq!(evt.weapon_name.as_deref(), Some("weapon_ak47"));

        // Troca para M4A1-S (fora do filtro de armas): deve ignorar mesmo sendo 1-tap
        let m4_ready = with_active_weapon(
            make_payload("77", "77", "playing", "de_mirage", "live", 2, "live", 2, 2),
            "weapon_m4a1_silencer",
            20,
        );
        assert!(tracker.process(&m4_ready).is_none());
        let m4_tap = with_active_weapon(
            make_payload("77", "77", "playing", "de_mirage", "live", 2, "live", 3, 3),
            "weapon_m4a1_silencer",
            19,
        );
        assert!(tracker.process(&m4_tap).is_none());
    }

    #[test]
    fn test_gsi_tracker_round_and_map_reset_without_freezetime_false_positive() {
        let mut tracker = GsiTracker::new(true, true);

        let r1_kill = make_payload("100", "100", "playing", "de_inferno", "live", 1, "live", 1, 1);
        assert!(tracker.process(&r1_kill).is_some());

        // Pacote atrasado no freezetime do round 2 ainda contendo kill do round 1
        let r2_freeze = make_payload("100", "100", "playing", "de_inferno", "live", 2, "freezetime", 1, 1);
        assert!(tracker.process(&r2_freeze).is_none());

        let r2_start = make_payload("100", "100", "playing", "de_inferno", "live", 2, "live", 0, 0);
        assert!(tracker.process(&r2_start).is_none());

        let r2_kill = make_payload("100", "100", "playing", "de_inferno", "live", 2, "live", 1, 0);
        let evt_r2 = tracker.process(&r2_kill).expect("Deveria detectar primeira kill do round 2");
        assert_eq!(evt_r2.delta_kills, 1);
        assert_eq!(evt_r2.round_number, Some(2));

        // Troca de mapa reseta estado
        let new_map_kill = make_payload("100", "100", "playing", "de_dust2", "live", 0, "live", 1, 0);
        let evt_map = tracker.process(&new_map_kill).expect("Deveria detectar kill no novo mapa");
        assert_eq!(evt_map.map_name.as_deref(), Some("de_dust2"));
        assert_eq!(evt_map.round_number, Some(0));

        // Menu limpa tudo
        let menu = make_payload("100", "100", "menu", "de_dust2", "live", 0, "live", 0, 0);
        assert!(tracker.process(&menu).is_none());
    }

    #[test]
    fn test_gsi_tracker_headshot_only_filter() {
        let mut tracker = GsiTracker::new(false, true);
        let body = make_payload("1", "1", "playing", "de_nuke", "live", 1, "live", 1, 0);
        assert!(tracker.process(&body).is_none());

        let hs = make_payload("1", "1", "playing", "de_nuke", "live", 1, "live", 2, 1);
        let evt = tracker.process(&hs).unwrap();
        assert_eq!(evt.delta_headshots, 1);
    }

    #[test]
    fn test_multikill_aggregator_extends_min_kills_and_respects_max_window() {
        let mut agg = MultiKillAggregator::new(Duration::from_secs(3), Duration::from_secs(10));
        let t0 = Instant::now();
        let make_evt = |hs, one_tap| KillEvent {
            delta_kills: 1,
            delta_headshots: hs,
            total_round_kills: 1,
            total_round_headshots: hs,
            map_name: Some("de_mirage".to_string()),
            round_number: Some(4),
            weapon_name: Some("weapon_ak47".to_string()),
            is_one_tap: one_tap,
        };

        assert!(agg.on_kill(make_evt(0, false), t0).is_none());
        assert!(agg.on_kill(make_evt(1, false), t0 + Duration::from_secs(2)).is_none());
        assert!(agg.poll_ready(t0 + Duration::from_secs(4)).is_none());
        assert!(agg.on_kill(make_evt(0, false), t0 + Duration::from_millis(4500)).is_none());
        assert!(agg.poll_ready(t0 + Duration::from_secs(7)).is_none());

        let trigger = agg
            .poll_ready(t0 + Duration::from_millis(7500))
            .expect("Deveria fechar o clip agrupado");
        assert_eq!(trigger.kills, 3);
        assert_eq!(trigger.headshots, 1);
        assert_eq!(trigger.reason_label, "3k_hs");

        // Filtro mínimo de 2 kills descarta kill isolada
        let mut agg_2k =
            MultiKillAggregator::with_min_kills(Duration::from_secs(3), Duration::from_secs(10), 2);
        assert!(agg_2k.on_kill(make_evt(1, true), t0).is_none());
        assert!(agg_2k.poll_ready(t0 + Duration::from_secs(4)).is_none());

        // Mas dispara quando há 2 kills agrupadas
        let c0 = t0 + Duration::from_secs(10);
        assert!(agg_2k.on_kill(make_evt(0, false), c0).is_none());
        assert!(agg_2k.on_kill(make_evt(1, false), c0 + Duration::from_secs(1)).is_none());
        let trigger_2k = agg_2k.poll_ready(c0 + Duration::from_secs(5)).unwrap();
        assert_eq!(trigger_2k.kills, 2);
        assert_eq!(trigger_2k.reason_label, "2k_hs");

        // Teste do limite máximo da janela multi-kill (10s)
        let b0 = t0 + Duration::from_secs(20);
        assert!(agg.on_kill(make_evt(0, false), b0).is_none());
        assert!(agg.on_kill(make_evt(0, false), b0 + Duration::from_secs(3)).is_none());
        assert!(agg.on_kill(make_evt(0, false), b0 + Duration::from_secs(6)).is_none());
        assert!(agg.on_kill(make_evt(0, false), b0 + Duration::from_secs(9)).is_none());
        let split = agg
            .on_kill(make_evt(1, true), b0 + Duration::from_secs(12))
            .expect("Deveria cortar clip ao atingir janela máxima");
        assert_eq!(split.kills, 4);
        assert_eq!(split.reason_label, "4k");

        let next = agg.poll_ready(b0 + Duration::from_secs(15)).unwrap();
        assert_eq!(next.kills, 1);
        assert_eq!(next.headshots, 1);
        assert_eq!(next.reason_label, "1tap");
    }

    #[test]
    fn test_gsi_http_server_handles_post_continue_auth_and_errors() {
        let (tx, rx) = mpsc::channel();
        let server = GsiHttpServer::start(
            "127.0.0.1",
            0,
            "/gsi".to_string(),
            Some("tok123".to_string()),
            tx,
        )
        .unwrap();
        let addr = server.bound_addr();

        let res_get = send_raw_http(addr, b"GET /gsi HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        assert!(res_get.starts_with("HTTP/1.1 405"));

        let res_404 = send_raw_http(
            addr,
            b"POST /other HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 2\r\n\r\n{}",
        );
        assert!(res_404.starts_with("HTTP/1.1 404"));

        let bad_body = r#"{"auth":{"token":"wrong"}}"#;
        let bad_req = format!(
            "POST /gsi HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\n\r\n{bad_body}",
            bad_body.len()
        );
        let res_401 = send_raw_http(addr, bad_req.as_bytes());
        assert!(res_401.starts_with("HTTP/1.1 401"));

        let ok_body = r#"{"provider":{"steamid":"42"},"player":{"steamid":"42","activity":"playing","state":{"round_kills":1,"round_killhs":1}},"auth":{"token":"tok123"}}"#;
        let ok_req = format!(
            "POST /gsi HTTP/1.1\r\nHost: 127.0.0.1\r\nExpect: 100-continue\r\nContent-Length: {}\r\n\r\n{ok_body}",
            ok_body.len()
        );
        let res_ok = send_raw_http(addr, ok_req.as_bytes());
        assert!(res_ok.contains("100 Continue"));
        assert!(res_ok.contains("200 OK"));

        let received = rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(received.player.unwrap().state.unwrap().round_killhs, Some(1));

        server.stop();
    }
}
