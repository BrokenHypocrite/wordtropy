import { useCallback, useEffect, useState } from "react";
import * as api from "./api";
import type { CandidatesView, GameView, Settings, Suggestion, Tile, WordListInfo } from "./types";
import { Cheat } from "./components/Cheat";
import { Logo } from "./components/Logo";
import { TileBoard, type CurrentRow } from "./components/TileBoard";
import { SuggestionsPanel } from "./components/SuggestionsPanel";
import { CandidateList } from "./components/CandidateList";
import { Controls } from "./components/Controls";
import { SettingsPanel } from "./components/SettingsPanel";

const EMPTY_VIEW: GameView = { rows: [], solved: false, remaining: 0 };

function freshRow(): CurrentRow {
  return { letters: ["", "", "", "", ""], tiles: ["gray", "gray", "gray", "gray", "gray"] };
}

function nextTile(t: Tile): Tile {
  return t === "gray" ? "yellow" : t === "yellow" ? "green" : "gray";
}

function answersLabel(n: number): string {
  return `${n.toLocaleString()} possible ${n === 1 ? "answer" : "answers"} remaining`;
}

export function App() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [wordLists, setWordLists] = useState<WordListInfo[]>([]);
  const [session, setSession] = useState<number | null>(null);
  const [view, setView] = useState<GameView>(EMPTY_VIEW);
  const [suggestions, setSuggestions] = useState<Suggestion[]>([]);
  const [cands, setCands] = useState<CandidatesView | null>(null);
  const [current, setCurrent] = useState<CurrentRow>(freshRow());
  const [loading, setLoading] = useState(false);

  const refresh = useCallback(
    async (id: number, topN: number) => {
      setLoading(true);
      try {
        const [sug, cv] = await Promise.all([api.suggest(id, topN), api.candidates(id, 20000)]);
        setSuggestions(sug);
        setCands(cv);
      } finally {
        setLoading(false);
      }
    },
    []
  );

  const startGame = useCallback(
    async (s: Settings) => {
      const id = await api.newGame();
      setSession(id);
      setView(EMPTY_VIEW);
      setCurrent(freshRow());
      await refresh(id, s.topN);
    },
    [refresh]
  );

  // Initial load.
  useEffect(() => {
    (async () => {
      const [s, wl] = await Promise.all([api.getSettings(), api.listWordLists()]);
      setSettings(s);
      setWordLists(wl);
      await startGame(s);
    })();
  }, [startGame]);

  // Apply theme.
  useEffect(() => {
    if (settings) document.documentElement.setAttribute("data-theme", settings.theme);
  }, [settings]);

  const applySettings = useCallback(
    async (s: Settings) => {
      setSettings(s);
      await api.setSettings(s);
      await startGame(s);
    },
    [startGame]
  );

  const doSubmit = useCallback(async () => {
    if (session === null || !settings) return;
    if (current.letters.some((l) => l === "")) return;
    const word = current.letters.join("").toLowerCase();
    const gv = await api.submitGuess(session, word, current.tiles);
    setView(gv);
    setCurrent(freshRow());
    await refresh(session, settings.topN);
  }, [session, settings, current, refresh]);

  const doUndo = useCallback(async () => {
    if (session === null || !settings) return;
    const gv = await api.undo(session);
    setView(gv);
    setCurrent(freshRow());
    await refresh(session, settings.topN);
  }, [session, settings, refresh]);

  const doReset = useCallback(async () => {
    if (session === null || !settings) return;
    const id = await api.reset(session);
    setSession(id);
    setView(EMPTY_VIEW);
    setCurrent(freshRow());
    await refresh(id, settings.topN);
  }, [session, settings, refresh]);

  const cycleTile = useCallback((i: number) => {
    setCurrent((c) => {
      const tiles = c.tiles.slice() as Tile[];
      tiles[i] = nextTile(tiles[i]);
      return { ...c, tiles };
    });
  }, []);

  const pickSuggestion = useCallback((word: string) => {
    setCurrent((c) => ({ ...c, letters: word.toUpperCase().split("") }));
  }, []);

  const editing = !view.solved && view.rows.length < 6;

  // Keyboard input for the editable row.
  useEffect(() => {
    if (!editing) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Enter") {
        doSubmit();
      } else if (e.key === "Backspace") {
        setCurrent((c) => {
          const letters = c.letters.slice();
          for (let i = 4; i >= 0; i--) {
            if (letters[i] !== "") {
              letters[i] = "";
              break;
            }
          }
          return { ...c, letters };
        });
      } else if (/^[a-zA-Z]$/.test(e.key)) {
        setCurrent((c) => {
          const letters = c.letters.slice();
          const idx = letters.findIndex((l) => l === "");
          if (idx >= 0) letters[idx] = e.key.toUpperCase();
          return { ...c, letters };
        });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [editing, doSubmit]);

  const canSubmit = editing && current.letters.every((l) => l !== "");
  const remaining = cands ? cands.total : view.remaining;

  return (
    <div className="app">
      <div className="col left">
        <div className="brand">
          <Logo size={52} />
          <div>
            <h1>WORDTROPY</h1>
            <p className="subtitle">Information-theory Wordle solver</p>
          </div>
        </div>
        <TileBoard rows={view.rows} current={editing ? current : null} onCycleTile={cycleTile} />
        <div className="controls">
          <Controls
            canSubmit={canSubmit}
            canUndo={view.rows.length > 0}
            onSubmit={doSubmit}
            onUndo={doUndo}
            onReset={doReset}
          />
          <Cheat />
        </div>
        {view.solved ? (
          <p className="solved">Solved in {view.rows.length}! 🎉</p>
        ) : (
          <p className="muted">{answersLabel(remaining)}</p>
        )}
      </div>

      <div className="col right">
        <SuggestionsPanel suggestions={suggestions} loading={loading} onPick={pickSuggestion} />
        <CandidateList cands={cands} />
        {settings && (
          <SettingsPanel settings={settings} wordLists={wordLists} onChange={applySettings} />
        )}
      </div>
    </div>
  );
}
