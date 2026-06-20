// Mirrors the Rust serde DTOs (camelCase) from engine::session and the command layer.

export type Tile = "gray" | "yellow" | "green";

export interface PastAnswerInfo {
  daysAgo: number;
  recencyFactor: number;
}

export interface Suggestion {
  word: string;
  entropy: number;
  expGuesses: number;
  isCandidate: boolean;
  prior: number;
  pastAnswer: PastAnswerInfo | null;
}

export interface WeightedWord {
  word: string;
  weight: number;
  prior: number;
  entropy: number | null;
  pastAnswer: PastAnswerInfo | null;
}

export interface RowView {
  word: string;
  tiles: Tile[];
  realizedBits: number;
}

export interface GameView {
  rows: RowView[];
  solved: boolean;
  remaining: number;
  widened: boolean;
}

export interface CandidatesView {
  total: number;
  words: WeightedWord[];
}

export interface Settings {
  mode: "greedy" | "weighted";
  hardMode: boolean;
  pool: "original" | "current" | "full";
  pastAnswerMode: "off" | "recency" | "hardExclude";
  theme: "light" | "dark" | "colorblind";
  twoStep: boolean;
}

export interface WordListInfo {
  id: string;
  label: string;
  count: number;
}
