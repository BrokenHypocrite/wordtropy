//! App state: persisted settings + a store of live sessions.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use wordtropy_engine::matrix::PatternMatrix;
use wordtropy_engine::session::{PastAnswerMode, PoolChoice, Session, SessionConfig, Suggestion};
use wordtropy_engine::solver::EngineMode;

/// User-facing settings, persisted to app config.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub mode: String,            // "greedy" | "weighted"
    pub hard_mode: bool,
    pub pool: String,            // "original" | "current" | "full"
    pub past_answer_mode: String, // "off" | "recency" | "hardExclude"
    pub theme: String,           // "light" | "dark" | "colorblind"
    pub two_step: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            mode: "weighted".into(),
            hard_mode: false,
            pool: "full".into(),
            past_answer_mode: "recency".into(),
            theme: "dark".into(),
            two_step: true,
        }
    }
}

impl Settings {
    /// Translate settings into an engine SessionConfig. `today` is the player's *local* civil
    /// date as a day-number since the Unix epoch (NYT rolls the puzzle at local midnight); the
    /// frontend computes it so the timezone is the user's, not UTC.
    pub fn to_config(&self, today: i64) -> SessionConfig {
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
            two_step: self.two_step,
            today,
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
    /// Live past-answer updates (CSV) fetched from the NYT API, merged over the bundled history.
    pub extra_past: String,
    /// Opener suggestions cached per (pool, mode, two_step) so repeat new games are instant.
    pub opener_cache: HashMap<String, Vec<Suggestion>>,
    /// Precomputed pattern matrices keyed by pool id, shared into sessions.
    pub matrices: HashMap<String, Arc<PatternMatrix>>,
}

impl AppState {
    pub fn new(settings: Settings) -> Self {
        AppState {
            settings,
            sessions: HashMap::new(),
            next_id: 1,
            extra_past: String::new(),
            opener_cache: HashMap::new(),
            matrices: HashMap::new(),
        }
    }

    /// Cache key for the opener under the current engine settings.
    pub fn opener_key(&self) -> String {
        format!(
            "{}|{}|{}",
            self.settings.pool, self.settings.mode, self.settings.two_step
        )
    }

    /// Create a fresh session from current settings for the given local `today` day-number.
    pub fn create_session(&mut self, today: i64) -> Result<SessionId, String> {
        let cfg = self.settings.to_config(today);
        let mut session = Session::new(cfg, &self.extra_past).map_err(|e| format!("{:?}", e))?;
        if let Some(m) = self.matrices.get(&self.settings.pool) {
            session.attach_matrix(m.clone());
        }
        self.insert(session)
    }

    /// Create a practice session with a random secret (seeded by the current time).
    pub fn create_practice(&mut self, today: i64) -> Result<SessionId, String> {
        let cfg = self.settings.to_config(today);
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let mut session =
            Session::new_practice(cfg, seed, &self.extra_past).map_err(|e| format!("{:?}", e))?;
        if let Some(m) = self.matrices.get(&self.settings.pool) {
            session.attach_matrix(m.clone());
        }
        self.insert(session)
    }

    fn insert(&mut self, session: Session) -> Result<SessionId, String> {
        let id = self.next_id;
        self.next_id += 1;
        self.sessions.insert(id, session);
        Ok(id)
    }
}
