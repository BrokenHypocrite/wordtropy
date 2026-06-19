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
export const newGame = () => invoke<number>("new_game");
export const reset = (session: number) => invoke<number>("reset", { session });
export const suggest = (session: number, topN: number) =>
  invoke<Suggestion[]>("suggest", { session, topN });
export const submitGuess = (session: number, guess: string, pattern: Tile[]) =>
  invoke<GameView>("submit_guess", { session, guess, pattern });
export const undo = (session: number) => invoke<GameView>("undo", { session });
export const candidates = (session: number, limit: number) =>
  invoke<CandidatesView>("candidates", { session, limit });
export const ensureMatrix = (listId: string) =>
  invoke<void>("ensure_matrix", { listId });

export const onMatrixProgress = (cb: (pct: number) => void) =>
  listen<number>("matrix-progress", (e) => cb(e.payload));
