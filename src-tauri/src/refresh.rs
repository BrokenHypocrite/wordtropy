//! Launch-time refresh of past answers from the official NYT Wordle API. Best-effort and
//! offline-safe: failures simply stop the loop. Fetched answers are appended to an app-data CSV
//! and merged over the bundled history so recency weighting and the cheat stay current.

use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use wordtropy_engine::recency::{civil_from_days, PastAnswers};

const MAX_FETCH: usize = 400;
const MAX_FAILS: usize = 3;

fn updates_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|d| d.join("past-answers-updates.csv"))
}

/// Read the persisted updates CSV (empty if none yet).
pub fn read_updates(app: &AppHandle) -> String {
    updates_path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
}

fn fetch_solution(agent: &ureq::Agent, y: i64, m: u32, d: u32) -> Option<String> {
    let url = format!("https://www.nytimes.com/svc/wordle/v2/{:04}-{:02}-{:02}.json", y, m, d);
    let body = agent.get(&url).call().ok()?.into_string().ok()?;
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let sol = v.get("solution")?.as_str()?.trim().to_lowercase();
    if sol.len() == 5 && sol.chars().all(|c| c.is_ascii_lowercase()) {
        Some(sol)
    } else {
        None
    }
}

/// Fetch missing daily answers through `today_daynum`, append to the updates file, and return the
/// full updates CSV (to install into app state).
pub fn refresh(app: &AppHandle, today_daynum: i64) -> String {
    let mut out = read_updates(app);
    let merged = PastAnswers::load_default_with_extra(&out);
    let mut day = match merged.latest_day() {
        Some(latest) => latest + 1,
        None => return out,
    };
    if day > today_daynum {
        return out;
    }

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .build();
    let mut fetched = 0usize;
    let mut fails = 0usize;
    while day <= today_daynum && fetched < MAX_FETCH && fails < MAX_FAILS {
        let (y, m, d) = civil_from_days(day);
        match fetch_solution(&agent, y, m, d) {
            Some(word) => {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(&format!("{:04}-{:02}-{:02},{}\n", y, m, d, word));
                fetched += 1;
                fails = 0;
            }
            None => fails += 1,
        }
        day += 1;
    }

    if fetched > 0 {
        if let Some(p) = updates_path(app) {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&p, &out);
        }
    }
    out
}
