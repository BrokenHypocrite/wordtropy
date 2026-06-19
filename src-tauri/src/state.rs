//! App state: persisted settings + a store of live sessions.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use wordtropy_engine::session::{PastAnswerMode, PoolChoice, Session, SessionConfig};
use wordtropy_engine::solver::EngineMode;

/// Today as a day-number since the Unix epoch (matches recency::days_from_civil).
pub fn today_daynum() -> i64 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    (secs / 86_400) as i64
}

/// User-facing settings, persisted to app config.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub mode: String,            // "greedy" | "weighted"
    pub hard_mode: bool,
    pub pool: String,            // "original" | "current" | "full"
    pub past_answer_mode: String, // "off" | "recency" | "hardExclude"
    pub theme: String,           // "light" | "dark" | "colorblind"
    pub top_n: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            mode: "weighted".into(),
            hard_mode: false,
            pool: "current".into(),
            past_answer_mode: "recency".into(),
            theme: "dark".into(),
            top_n: 10,
        }
    }
}

impl Settings {
    /// Translate settings into an engine SessionConfig for today.
    pub fn to_config(&self) -> SessionConfig {
        SessionConfig {
            mode: match self.mode.as_str() {
                "greedy" => EngineMode::GreedyEntropy,
                _ => EngineMode::WeightedTiebreak,
            },
            hard_mode: self.hard_mode,
            pool: match self.pool.as_str() {
                "original" => PoolChoice::Original,
                "full" => PoolChoice::FullList,
                _ => PoolChoice::Current,
            },
            past_answer_mode: match self.past_answer_mode.as_str() {
                "off" => PastAnswerMode::Off,
                "hardExclude" => PastAnswerMode::HardExclude,
                _ => PastAnswerMode::RecencyWeighted,
            },
            today: today_daynum(),
        }
    }
}

/// Identifies a live session.
pub type SessionId = u64;

/// Global app state behind a Mutex.
pub struct AppState {
    pub settings: Settings,
    pub sessions: HashMap<SessionId, Session>,
    pub next_id: SessionId,
}

impl AppState {
    pub fn new(settings: Settings) -> Self {
        AppState {
            settings,
            sessions: HashMap::new(),
            next_id: 1,
        }
    }

    /// Create a fresh session from current settings; returns its id.
    pub fn create_session(&mut self) -> Result<SessionId, String> {
        let cfg = self.settings.to_config();
        let session = Session::new(cfg).map_err(|e| format!("{:?}", e))?;
        let id = self.next_id;
        self.next_id += 1;
        self.sessions.insert(id, session);
        Ok(id)
    }
}
