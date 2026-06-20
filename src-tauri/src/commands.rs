//! Tauri command surface (IPC). No solving logic here; delegates to the engine session.

use crate::state::{AppState, Settings, SessionId};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use wordtropy_engine::pattern::{Pattern, Tile};
use wordtropy_engine::session::{CandidatesView, GameView, Suggestion};
use wordtropy_engine::words::Word;

type Cmd<T> = Result<T, String>;

fn parse_pattern(tiles: &[String]) -> Cmd<Pattern> {
    if tiles.len() != 5 {
        return Err(format!("expected 5 tiles, got {}", tiles.len()));
    }
    let mut arr = [Tile::Gray; 5];
    for (i, t) in tiles.iter().enumerate() {
        arr[i] = match t.as_str() {
            "gray" => Tile::Gray,
            "yellow" => Tile::Yellow,
            "green" => Tile::Green,
            other => return Err(format!("bad tile '{}'", other)),
        };
    }
    Ok(Pattern::from_tiles(arr))
}

fn with_session<T>(
    state: &State<'_, Mutex<AppState>>,
    id: SessionId,
    f: impl FnOnce(&mut wordtropy_engine::session::Session) -> T,
) -> Cmd<T> {
    let mut app = state.lock().map_err(|_| "state poisoned".to_string())?;
    let s = app
        .sessions
        .get_mut(&id)
        .ok_or_else(|| format!("no session {}", id))?;
    Ok(f(s))
}

/// Word list metadata for the settings UI.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordListInfo {
    pub id: String,
    pub label: String,
    pub count: usize,
}

#[tauri::command]
pub fn get_settings(state: State<'_, Mutex<AppState>>) -> Cmd<Settings> {
    Ok(state.lock().map_err(|_| "state poisoned")?.settings.clone())
}

#[tauri::command]
pub fn set_settings(
    app_handle: AppHandle,
    state: State<'_, Mutex<AppState>>,
    settings: Settings,
) -> Cmd<()> {
    let mut app = state.lock().map_err(|_| "state poisoned")?;
    crate::persist::save_settings(&app_handle, &settings);
    app.settings = settings;
    Ok(())
}

#[tauri::command]
pub fn list_word_lists() -> Cmd<Vec<WordListInfo>> {
    use wordtropy_engine::words::{load_answers, load_answers_current, load_guesses};
    Ok(vec![
        WordListInfo {
            id: "original".into(),
            label: "Original".into(),
            count: load_answers().map(|v| v.len()).unwrap_or(0),
        },
        WordListInfo {
            id: "current".into(),
            label: "Curated".into(),
            count: load_answers_current().map(|v| v.len()).unwrap_or(0),
        },
        WordListInfo {
            id: "full".into(),
            label: "Full list".into(),
            count: load_guesses().map(|v| v.len()).unwrap_or(0),
        },
    ])
}

#[tauri::command]
pub fn new_game(state: State<'_, Mutex<AppState>>, today: i64) -> Cmd<SessionId> {
    let mut app = state.lock().map_err(|_| "state poisoned")?;
    app.create_session(today)
}

#[tauri::command]
pub fn reset(state: State<'_, Mutex<AppState>>, session: SessionId, today: i64) -> Cmd<SessionId> {
    let mut app = state.lock().map_err(|_| "state poisoned")?;
    app.sessions.remove(&session);
    app.create_session(today)
}

#[tauri::command]
pub fn suggest(
    state: State<'_, Mutex<AppState>>,
    session: SessionId,
    top_n: usize,
) -> Cmd<Vec<Suggestion>> {
    let mut app = state.lock().map_err(|_| "state poisoned".to_string())?;
    let fresh = app.sessions.get(&session).map(|s| s.is_fresh()).unwrap_or(false);
    let key = app.opener_key();
    if fresh {
        if let Some(cached) = app.opener_cache.get(&key) {
            return Ok(cached.iter().take(top_n).cloned().collect());
        }
    }
    let sugg = app
        .sessions
        .get_mut(&session)
        .ok_or_else(|| format!("no session {}", session))?
        .suggest(top_n);
    if fresh {
        app.opener_cache.insert(key, sugg.clone());
    }
    Ok(sugg)
}

#[tauri::command]
pub fn submit_guess(
    state: State<'_, Mutex<AppState>>,
    session: SessionId,
    guess: String,
    pattern: Vec<String>,
) -> Cmd<GameView> {
    let word = Word::parse(&guess).map_err(|e| format!("{:?}", e))?;
    let pat = parse_pattern(&pattern)?;
    with_session(&state, session, |s| s.submit(word, pat))
}

#[tauri::command]
pub fn undo(state: State<'_, Mutex<AppState>>, session: SessionId) -> Cmd<GameView> {
    with_session(&state, session, |s| s.undo())
}

#[tauri::command]
pub fn new_practice(state: State<'_, Mutex<AppState>>, today: i64) -> Cmd<SessionId> {
    let mut app = state.lock().map_err(|_| "state poisoned")?;
    app.create_practice(today)
}

#[tauri::command]
pub fn practice_guess(
    state: State<'_, Mutex<AppState>>,
    session: SessionId,
    guess: String,
) -> Cmd<GameView> {
    let word = Word::parse(&guess).map_err(|e| format!("{:?}", e))?;
    with_session(&state, session, |s| s.practice_guess(word))
}

#[tauri::command]
pub fn reveal(state: State<'_, Mutex<AppState>>, session: SessionId) -> Cmd<Option<String>> {
    with_session(&state, session, |s| s.reveal())
}

#[tauri::command]
pub fn candidates(
    state: State<'_, Mutex<AppState>>,
    session: SessionId,
    limit: usize,
) -> Cmd<CandidatesView> {
    with_session(&state, session, |s| s.candidates(limit))
}

/// Reveal today's answer from the bundled NYT history (the "cheat"). `None` if today's date
/// isn't in the shipped data yet (it may lag the live puzzle).
#[tauri::command]
pub fn todays_word(state: State<'_, Mutex<AppState>>, today: i64) -> Cmd<Option<String>> {
    use wordtropy_engine::recency::PastAnswers;
    let app = state.lock().map_err(|_| "state poisoned")?;
    Ok(PastAnswers::load_default_with_extra(&app.extra_past)
        .word_on(today)
        .map(|w| w.as_str()))
}

/// Open an https URL in the user's default browser (used by the help window's source links).
#[tauri::command]
pub fn open_external(url: String) -> Cmd<()> {
    if !url.starts_with("https://") {
        return Err("only https URLs are allowed".into());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        std::process::Command::new(opener)
            .arg(&url)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Ensure the pattern matrix for the active answer pool is built (rayon), cached to app-data, and
/// installed into app state. Emits `matrix-progress` (0..100) while building. Returns quickly if
/// the matrix is already in memory or on disk.
#[tauri::command]
pub fn ensure_matrix(app: AppHandle, state: State<'_, Mutex<AppState>>) -> Cmd<()> {
    use std::sync::Arc;
    use wordtropy_engine::matrix::PatternMatrix;
    use wordtropy_engine::session::{pool_lists, PoolChoice};
    use wordtropy_engine::words::list_hash;

    // Pool to build (skip if already in memory) + the live updates to augment with.
    let (pool, extra_past) = {
        let app_state = state.lock().map_err(|_| "state poisoned")?;
        if app_state.matrices.contains_key(&app_state.settings.pool) {
            let _ = app.emit("matrix-progress", 100u32);
            return Ok(());
        }
        (app_state.settings.pool.clone(), app_state.extra_past.clone())
    };

    let pool_choice = match pool.as_str() {
        "original" => PoolChoice::Original,
        "full" => PoolChoice::FullList,
        _ => PoolChoice::Current,
    };
    let (guesses, answers) = pool_lists(pool_choice, &extra_past).map_err(|e| format!("{:?}", e))?;

    let cache_path = app.path().app_data_dir().ok().map(|d| {
        d.join(format!(
            "matrix-{}-{:x}-{:x}.bin",
            pool,
            list_hash(&guesses),
            list_hash(&answers)
        ))
    });

    // Try the on-disk cache first.
    let matrix = match cache_path.as_ref().and_then(|p| PatternMatrix::load(p).ok()) {
        Some(m) if m.guesses() == guesses.len() && m.answers() == answers.len() => m,
        _ => {
            let total = guesses.len().max(1);
            let step = (total / 100).max(1);
            let m = PatternMatrix::build_with_progress(&guesses, &answers, |row| {
                if row % step == 0 {
                    let _ = app.emit("matrix-progress", (row * 100 / total) as u32);
                }
            });
            if let Some(p) = cache_path.as_ref() {
                if let Some(dir) = p.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = m.save(p);
            }
            m
        }
    };

    {
        let mut app_state = state.lock().map_err(|_| "state poisoned")?;
        app_state.matrices.insert(pool, Arc::new(matrix));
    }
    let _ = app.emit("matrix-progress", 100u32);
    Ok(())
}
