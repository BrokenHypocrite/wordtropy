// Typed wrappers over the Tauri IPC surface. All solving happens in Rust.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  CandidatesView,
  GameView,
  Settings,
  Suggestion,
  Tile,
  WordListInfo,
} from "./types";

export const getSettings = () => invoke<Settings>("get_settings");
export const setSettings = (settings: Settings) =>
  invoke<void>("set_settings", { settings });
export const listWordLists = () => invoke<WordListInfo[]>("list_word_lists");
/** Local civil date as a day-number since the Unix epoch; matches the engine's
 *  days_from_civil and NYT's local-midnight puzzle rollover (not UTC). */
export const localToday = (): number => {
  const n = new Date();
  return Math.floor(Date.UTC(n.getFullYear(), n.getMonth(), n.getDate()) / 86_400_000);
};

export const newGame = () => invoke<number>("new_game", { today: localToday() });
export const reset = (session: number) =>
  invoke<number>("reset", { session, today: localToday() });
export const suggest = (session: number, topN: number) =>
  invoke<Suggestion[]>("suggest", { session, topN });
export const submitGuess = (session: number, guess: string, pattern: Tile[]) =>
  invoke<GameView>("submit_guess", { session, guess, pattern });
export const undo = (session: number) => invoke<GameView>("undo", { session });
export const newPractice = () => invoke<number>("new_practice", { today: localToday() });
export const practiceGuess = (session: number, guess: string) =>
  invoke<GameView>("practice_guess", { session, guess });
export const reveal = (session: number) => invoke<string | null>("reveal", { session });
export const candidates = (session: number, limit: number) =>
  invoke<CandidatesView>("candidates", { session, limit });
export const todaysWord = (today: number) =>
  invoke<string | null>("todays_word", { today });
export const openExternal = (url: string) => invoke<void>("open_external", { url });
export const ensureMatrix = (listId: string) =>
  invoke<void>("ensure_matrix", { listId });

export const onMatrixProgress = (cb: (pct: number) => void) =>
  listen<number>("matrix-progress", (e) => cb(e.payload));
