import type { ReactNode } from "react";
import { Funnel, History, Target } from "lucide-react";
import { openExternal } from "../api";
import { Logo } from "./Logo";

function Link({ href, children }: { href: string; children: ReactNode }) {
  return (
    <a
      href={href}
      className="exlink"
      onClick={(e) => {
        e.preventDefault();
        openExternal(href);
      }}
    >
      {children}
    </a>
  );
}

export function Help() {
  return (
    <div className="help">
      <div className="help-brand">
        <Logo size={44} />
        <div>
          <h1>Wordtropy</h1>
          <p className="subtitle">Information-theory Wordle solver</p>
        </div>
      </div>

      <h2>Two modes</h2>
      <p>
        <b>Assist</b> (the title-bar toggle): play Wordle wherever you like, the real NYT puzzle, an
        archive, a clone, or a Discord bot, and mirror the results here to get the next best guess.
        <b> Practice</b>: play a hidden word right in the app; it colors your guesses automatically
        and the same hints are available.
      </p>

      <h2>How to use it (Assist)</h2>
      <ol>
        <li>
          Enter your guess one of two ways: <b>type it</b> on your keyboard, or <b>click one of the
          top Suggestions</b> to drop that word straight into the board.
        </li>
        <li>
          Click each tile to cycle its color (gray, yellow, green) so the row matches what the game
          showed you, then press <b>Enter</b> and confirm to submit. You can fix a color right in
          that confirmation if you set one wrong.
        </li>
        <li>
          The <b>Suggestions</b> panel ranks the best next guesses, each with expected information
          (bits), an estimate of how many guesses remain, and a badge (see <b>What the badges mean</b>
          below).
        </li>
        <li>
          The <b>Candidates</b> panel lists every word still possible, with its likelihood,
          frequency, and expected information. It is searchable and sortable, and can hide past
          answers.
        </li>
        <li>Use Undo to take back a row, Reset to start over, and the eye button to peek at today's answer.</li>
      </ol>

      <h2>What the badges mean</h2>
      <div className="legend">
        <div className="legend-row">
          <span className="badge answer">
            <Target className="icon" />
          </span>
          <span>
            <b>Possible answer</b> (green): still a candidate for the secret, so guessing it could
            win outright.
          </span>
        </div>
        <div className="legend-row">
          <span className="badge probe">
            <Funnel className="icon" />
          </span>
          <span>
            <b>Information probe</b> (blue): likely not the secret, but it best splits the remaining
            words, eliminating or confirming many at once for maximum information.
          </span>
        </div>
        <div className="legend-row">
          <span className="badge past">
            <History className="icon" />
          </span>
          <span>
            <b>Past answer</b> (amber): NYT has used this word before (the number is how many days
            ago). It is down-weighted because answers rarely repeat soon; today's answer is never
            penalized.
          </span>
        </div>
      </div>

      <h2>Answer pools</h2>
      <p>
        In Settings you can choose which words can be the answer: <b>Original</b> (the 2,315 pre-NYT
        answers), <b>Curated</b> (original plus every word NYT has used), or <b>Full list</b> (any
        valid guess; the default). All pools auto-include NYT's latest answers, and if a pool ever
        can't contain the answer the solver automatically widens to the full word list so it never
        gets stuck.
      </p>

      <h2>The idea: entropy</h2>
      <p>
        Each guess partitions the remaining possible answers into buckets by the color pattern it
        would produce. A guess's <b>entropy</b> is the expected number of bits of information it
        reveals. Higher entropy means it splits the possibilities more evenly and shrinks the
        search space faster. Picking the highest-entropy word each turn is the method from the
        Aladaileh et al. paper this app is built on.
      </p>

      <h2>Beyond the paper</h2>
      <ul>
        <li>
          <b>Frequency-weighted priors:</b> common English words are more likely to be answers, so
          candidates are weighted by word frequency (blended from Google Books and a conversational
          corpus) rather than treated as equally likely.
        </li>
        <li>
          <b>Recency weighting:</b> NYT rarely reuses a recent answer, so previously-used words are
          down-weighted with an age-based decay. Today's answer is never penalized.
        </li>
        <li>
          <b>Expected-guesses objective:</b> instead of raw entropy, the solver minimizes the
          estimated total guesses and prefers a word that could win outright on a tie.
        </li>
        <li>
          <b>Exploratory guessing:</b> when many candidates remain, a non-candidate word is allowed
          if it splits the set better.
        </li>
      </ul>
      <p className="muted">
        On the full answer set this reaches ~3.47 average guesses and a 100% solve rate (the exact
        dynamic-programming optimum is ~3.42).
      </p>

      <h2>Sources &amp; credits</h2>
      <ul className="sources">
        <li>
          Aladaileh, Stephens, Alqaisi, Wu (2026), <i>Solving Wordle Using Information Theory</i>,
          NEJCS:{" "}
          <Link href="https://orb.binghamton.edu/nejcs/vol8/iss1/6">orb.binghamton.edu</Link>
        </li>
        <li>
          3Blue1Brown, <i>Solving Wordle using information theory</i>:{" "}
          <Link href="https://www.youtube.com/watch?v=v68zYyaEmEA">youtube.com</Link>
        </li>
        <li>
          Bertsimas &amp; Paskov (2022), <i>An exact and interpretable solution to Wordle</i> (the
          ~3.42 optimum).
        </li>
        <li>
          Pattern-computation reference, jonhoo/roget:{" "}
          <Link href="https://github.com/jonhoo/roget">github.com/jonhoo/roget</Link>
        </li>
        <li>
          Word lists (original Wordle), cfreshman gist:{" "}
          <Link href="https://gist.github.com/cfreshman/a03ef2cba789d8cf00c08f767e0fad7b">gist</Link>
        </li>
        <li>
          Daily answer history, the official NYT Wordle API:{" "}
          <Link href="https://www.nytimes.com/games/wordle/index.html">nytimes.com</Link>
        </li>
        <li>
          Frequencies, Google Books Ngram (via 3b1b) and OpenSubtitles:{" "}
          <Link href="https://github.com/hermitdave/FrequencyWords">FrequencyWords</Link>
        </li>
      </ul>
      <p className="muted">
        Word lists and answer data belong to their respective owners; Wordle is a New York Times
        game. This is a personal, non-commercial project.
      </p>
    </div>
  );
}
