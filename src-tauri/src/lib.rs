//! Wordtropy desktop app: Tauri shell wrapping the engine session.

mod commands;
mod persist;
mod state;

use state::AppState;
use std::sync::Mutex;
use tauri::Manager;

/// Build and run the Wordtropy desktop application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let settings = persist::load_settings(&app.handle());
            app.manage(Mutex::new(AppState::new(settings)));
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
        let mut app = AppState::new(Settings::default());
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
