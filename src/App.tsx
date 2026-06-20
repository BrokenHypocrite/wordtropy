import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "./api";
import type { CandidatesView, GameView, Settings, Suggestion, Tile, WordListInfo } from "./types";
import { Cheat } from "./components/Cheat";
import { PracticePeek } from "./components/PracticePeek";
import { Logo } from "./components/Logo";
import { Titlebar } from "./components/Titlebar";
import { TileBoard, type CurrentRow } from "./components/TileBoard";
import { SuggestionsPanel } from "./components/SuggestionsPanel";
import { CandidateList } from "./components/CandidateList";
import { Controls } from "./components/Controls";
import { ConfirmSubmitModal } from "./components/ConfirmSubmitModal";
import { SettingsPanel } from "./components/SettingsPanel";
import { Splash } from "./components/Splash";
import { StatusBox, type StatusKind } from "./components/StatusBox";

const EMPTY_VIEW: GameView = { rows: [], solved: false, remaining: 0, widened: false };

const POOL_LABEL: Record<string, string> = {
  original: "original",
  current: "current",
  full: "full",
};
const TOP_N = 10;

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
  const [mode, setMode] = useState<"assist" | "practice">("assist");
  const [revealed, setRevealed] = useState<string | null>(null);
  const [suggestOpen, setSuggestOpen] = useState(true);
  const [candOpen, setCandOpen] = useState(true);
  const [building, setBuilding] = useState(false);
  const [matrixPct, setMatrixPct] = useState(0);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const readyPools = useRef<Set<string>>(new Set());

  const refresh = useCallback(async (id: number) => {
    setLoading(true);
    try {
      const [sug, cv] = await Promise.all([api.suggest(id, TOP_N), api.candidates(id, 20000)]);
      setSuggestions(sug);
      setCands(cv);
    } finally {
      setLoading(false);
    }
  }, []);

  const startGame = useCallback(
    async (m: "assist" | "practice", s: Settings) => {
      // Ensure the matrix for this pool is built (splash only the first time per pool).
      if (!readyPools.current.has(s.pool)) {
        setMatrixPct(0);
        setBuilding(true);
        await api.ensureMatrix();
        readyPools.current.add(s.pool);
        setBuilding(false);
      }
      const id = m === "practice" ? await api.newPractice() : await api.newGame();
      setSession(id);
      setView(EMPTY_VIEW);
      setCurrent(freshRow());
      setRevealed(null);
      await refresh(id);
    },
    [refresh]
  );

  // Matrix-build progress for the splash.
  useEffect(() => {
    const unlisten = api.onMatrixProgress((pct) => setMatrixPct(pct));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  // Initial load.
  useEffect(() => {
    (async () => {
      const [s, wl] = await Promise.all([api.getSettings(), api.listWordLists()]);
      setSettings(s);
      setWordLists(wl);
      await startGame("assist", s);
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
      await startGame(mode, s);
    },
    [startGame, mode]
  );

  const switchMode = useCallback(
    async (m: "assist" | "practice") => {
      if (!settings) return;
      setMode(m);
      // Suggestions and candidates start expanded in assist, collapsed in practice.
      setSuggestOpen(m === "assist");
      setCandOpen(m === "assist");
      await startGame(m, settings);
    },
    [startGame, settings]
  );

  const performSubmit = useCallback(async () => {
    if (session === null || !settings) return;
    if (current.letters.some((l) => l === "")) return;
    const word = current.letters.join("").toLowerCase();
    const gv =
      mode === "practice"
        ? await api.practiceGuess(session, word)
        : await api.submitGuess(session, word, current.tiles);
    setView(gv);
    setCurrent(freshRow());
    if (mode === "practice" && (gv.solved || gv.rows.length >= 6)) {
      setRevealed(await api.reveal(session));
    }
    await refresh(session);
  }, [session, settings, current, refresh, mode]);

  // Enter / Submit: in assist, confirm the colors first; in practice, submit directly.
  const doSubmit = useCallback(() => {
    if (session === null || !settings) return;
    if (current.letters.some((l) => l === "")) return;
    if (mode === "assist") {
      setConfirmOpen(true);
      return;
    }
    void performSubmit();
  }, [session, settings, current, mode, performSubmit]);

  const confirmSubmit = useCallback(async () => {
    setConfirmOpen(false);
    await performSubmit();
  }, [performSubmit]);

  const doUndo = useCallback(async () => {
    if (session === null || !settings) return;
    const gv = await api.undo(session);
    setView(gv);
    setCurrent(freshRow());
    setRevealed(null);
    await refresh(session);
  }, [session, settings, refresh]);

  const doReset = useCallback(async () => {
    if (session === null || !settings) return;
    if (mode === "practice") {
      await startGame("practice", settings);
      return;
    }
    const id = await api.reset(session);
    setSession(id);
    setView(EMPTY_VIEW);
    setCurrent(freshRow());
    await refresh(id);
  }, [session, settings, refresh, mode, startGame]);

  const cycleTile = useCallback(
    (i: number) => {
      if (mode === "practice") return;
      setCurrent((c) => {
        const tiles = c.tiles.slice() as Tile[];
        tiles[i] = nextTile(tiles[i]);
        return { ...c, tiles };
      });
    },
    [mode]
  );

  const pickSuggestion = useCallback((word: string) => {
    setCurrent((c) => ({ ...c, letters: word.toUpperCase().split("") }));
  }, []);

  const editing = !view.solved && view.rows.length < 6 && !revealed;

  // While the confirm modal is open: Enter submits, Escape goes back.
  useEffect(() => {
    if (!confirmOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Enter") confirmSubmit();
      else if (e.key === "Escape") setConfirmOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [confirmOpen, confirmSubmit]);

  // Keyboard input for the editable row (paused while the confirm modal is open).
  useEffect(() => {
    if (!editing || confirmOpen) return;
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
  }, [editing, confirmOpen, doSubmit]);

  const canSubmit = editing && current.letters.every((l) => l !== "");
  const remaining = cands ? cands.total : view.remaining;

  const poolLabel = settings ? POOL_LABEL[settings.pool] ?? settings.pool : "";
  const status: { kind: StatusKind; text: string } = view.solved
    ? { kind: "solved", text: `Solved in ${view.rows.length}!` }
    : revealed
    ? { kind: "lost", text: `Out of guesses. Answer: ${revealed.toUpperCase()}` }
    : view.widened
    ? { kind: "warn", text: `Not in ${poolLabel} list; widened to full (${remaining} left)` }
    : mode === "practice"
    ? { kind: "info", text: "Practice mode. Type a guess to begin." }
    : { kind: "info", text: answersLabel(remaining) };

  return (
    <>
      {building && <Splash pct={matrixPct} />}
      {confirmOpen && (
        <ConfirmSubmitModal
          current={current}
          onCycleTile={cycleTile}
          onConfirm={confirmSubmit}
          onCancel={() => setConfirmOpen(false)}
        />
      )}
      <Titlebar mode={mode} onMode={switchMode} />
      <div className="app">
        <div className="col left">
        <div className="brand">
          <Logo size={52} />
          <div>
            <h1>WORDTROPY</h1>
            <p className="subtitle">Information-theory Wordle solver</p>
          </div>
        </div>
        <TileBoard
          rows={view.rows}
          current={editing ? current : null}
          onCycleTile={cycleTile}
          colorable={mode === "assist"}
          showBits={mode === "assist"}
        />
        <div className="controls">
          <Controls
            canSubmit={canSubmit}
            canUndo={view.rows.length > 0}
            onSubmit={doSubmit}
            onUndo={doUndo}
            onReset={doReset}
            resetLabel={mode === "practice" ? "New word" : "Reset"}
          />
          {mode === "assist" ? <Cheat /> : <PracticePeek session={session} />}
        </div>
        <StatusBox kind={status.kind} text={status.text} />
        {settings && (
          <SettingsPanel settings={settings} wordLists={wordLists} onChange={applySettings} />
        )}
      </div>

        <div className="col right">
          <SuggestionsPanel
            suggestions={suggestions}
            loading={loading}
            onPick={pickSuggestion}
            open={suggestOpen}
            onToggle={() => setSuggestOpen((o) => !o)}
          />
          <CandidateList
            cands={cands}
            open={candOpen}
            onToggle={() => setCandOpen((o) => !o)}
          />
        </div>
      </div>
    </>
  );
}
