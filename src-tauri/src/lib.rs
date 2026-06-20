//! Wordtropy desktop app: Tauri shell wrapping the engine session.

mod commands;
mod persist;
mod refresh;
mod state;

use state::AppState;
use std::sync::Mutex;
use tauri::{Emitter, Manager};

/// Today as a day-number from the system clock (UTC; close enough to bound the refresh range).
fn system_today() -> i64 {
    (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        / 86_400) as i64
}

/// Build and run the Wordtropy desktop application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();

            // Set a high-res (256px) window icon so Windows downscales for the taskbar (crisp)
            // instead of upscaling a small default (pixelated).
            if let Some(win) = app.get_webview_window("main") {
                let rgba = include_bytes!("../icons/icon-256.rgba");
                let _ = win.set_icon(tauri::image::Image::new(rgba, 256, 256));
            }

            let settings = persist::load_settings(&handle);
            let mut st = AppState::new(settings);
            st.extra_past = refresh::read_updates(&handle);
            app.manage(Mutex::new(st));

            // Refresh past answers from the NYT API in the background; never blocks the UI.
            let bg = handle.clone();
            std::thread::spawn(move || {
                let updated = refresh::refresh(&bg, system_today());
                if let Some(state) = bg.try_state::<Mutex<AppState>>() {
                    if let Ok(mut s) = state.lock() {
                        s.extra_past = updated;
                    }
                }
                let _ = bg.emit("past-answers-updated", ());
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_settings,
            commands::list_word_lists,
            commands::new_game,
            commands::reset,
            commands::suggest,
            commands::submit_guess,
            commands::undo,
            commands::new_practice,
            commands::practice_guess,
            commands::reveal,
            commands::candidates,
            commands::todays_word,
            commands::open_external,
            commands::ensure_matrix,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Wordtropy");
}

#[cfg(test)]
mod tests {
    use crate::state::{AppState, Settings};

    #[test]
    fn new_game_submit_suggest_through_state() {
        // Exercise the engine path the commands use, without a Tauri runtime.
        let mut settings = Settings::default();
        settings.pool = "original".into(); // keep this fast (no matrix attached in the test)
        let mut app = AppState::new(settings);
        let id = app.create_session(20623).expect("session"); // 2026-06-19
        let s = app.sessions.get_mut(&id).unwrap();
        let first = s.suggest(5);
        assert!(!first.is_empty());
        // Submit the engine's top suggestion as if it were the secret's feedback.
        use wordtropy_engine::pattern::Pattern;
        use wordtropy_engine::words::Word;
        let g = Word::parse(&first[0].word).unwrap();
        let view = s.submit(g, Pattern(0)); // all-gray feedback
        assert_eq!(view.rows.len(), 1);
        assert!(view.remaining > 0);
    }
}
