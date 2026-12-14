// The code editor of the enclosure editor: CodeMirror 6 with a highlighter for the description
// language. Imported on demand, so the main bundle does not carry it.
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, HighlightStyle, indentUnit, StreamLanguage, syntaxHighlighting } from "@codemirror/language";
import { lintGutter, setDiagnostics } from "@codemirror/lint";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import { EditorState } from "@codemirror/state";
import {
  drawSelection,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  keymap,
  lineNumbers,
} from "@codemirror/view";
import { tags as t } from "@lezer/highlight";

import type { Diagnostic } from "./solver";

const DECLARATIONS = new Set([
  "drevezak", "enclosure", "view", "group", "param", "let", "fn", "extrude", "box", "panel", "wall", "text", "bounds",
  "node", "chamber", "duct", "branch", "radiator", "driver", "vent", "handle", "readout", "warn", "preset",
]);
const WORDS = new Set([
  "from", "to", "at", "front", "rear", "volume", "area", "length", "count", "label", "joined", "resistance", "mass",
  "compliance", "along", "normal", "tuned", "panels", "anchor", "in", "step", "moves", "keeping", "on", "else", "if",
  "for", "and", "or", "not",
]);
const UNITS = new Set(["mm", "cm", "m", "cm2", "m2", "L", "m3", "Hz", "kHz", "ms", "s", "deg", "rad", "g", "kg", "Pa"]);
const BUILTINS = new Set([
  "pi", "driver", "air", "extrusion", "open", "sqrt", "cbrt", "sin", "cos", "tan", "atan2", "hypot", "abs", "min", "max",
  "clamp", "round", "floor", "ceil", "exp", "log", "sum", "any", "all", "len", "rect", "poly", "path", "segment", "area",
  "length", "slot", "helmholtz", "vent_length", "sealed_resonance", "inner_end", "outer_end",
]);

interface Mode {
  /** The last token was a number: a word now is its unit. */
  number: boolean;
  /** Inside a string, outside any {…}. */
  string: boolean;
  /** Brace depth inside a string's {…}; 0 outside. */
  braces: number;
}

const language = StreamLanguage.define<Mode>({
  name: "drevezak",
  startState: () => ({ number: false, string: false, braces: 0 }),
  token(stream, s) {
    if (s.string) {
      if (stream.eat('"')) {
        s.string = false;
        return "string";
      }
      if (stream.eat("{")) {
        s.string = false;
        s.braces = 1;
        return "brace";
      }
      while (!stream.eol() && stream.peek() !== '"' && stream.peek() !== "{") {
        if (stream.next() === "\\") stream.next();
      }
      return "string";
    }
    if (stream.sol() && stream.match("##")) {
      stream.skipToEnd();
      return "docComment";
    }
    if (stream.eatSpace()) return null;
    if (stream.eat("#")) {
      stream.skipToEnd();
      return "comment";
    }
    const after = s.number;
    s.number = false;
    if (stream.match(/^\d+(\.\d+)?([eE][+-]?\d+)?/)) {
      s.number = true;
      return "number";
    }
    if (stream.match(/^[A-Za-z_]\w*/)) {
      const w = stream.current();
      if (after && UNITS.has(w)) return "unit";
      if (stream.start === 0 && DECLARATIONS.has(w)) return "keyword";
      if (WORDS.has(w)) return "operatorKeyword";
      if (w === "true" || w === "false") return "bool";
      if (BUILTINS.has(w)) return "standard";
      return "variableName";
    }
    if (after && stream.eat("%")) return "unit";
    if (stream.eat('"')) {
      s.string = true;
      return "string";
    }
    const c = stream.next();
    if (s.braces > 0 && c === "{") s.braces++;
    if (s.braces > 0 && c === "}" && --s.braces === 0) {
      s.string = true;
      return "brace";
    }
    return c && "()[]{},.:".includes(c) ? "punctuation" : "operator";
  },
  tokenTable: { standard: t.standard(t.variableName), unit: t.unit, docComment: t.docComment },
  languageData: { commentTokens: { line: "#" } },
});

const highlight = HighlightStyle.define([
  { tag: t.keyword, color: "var(--series-7)", fontWeight: "600" },
  { tag: t.operatorKeyword, color: "var(--series-7)" },
  { tag: t.docComment, color: "var(--series-6)", fontStyle: "italic" },
  { tag: t.comment, color: "var(--ink-2)", fontStyle: "italic" },
  { tag: t.number, color: "var(--series-2)" },
  { tag: t.unit, color: "var(--series-4)" },
  { tag: t.string, color: "var(--series-3)" },
  { tag: t.bool, color: "var(--series-2)" },
  { tag: t.standard(t.variableName), color: "var(--series-1)" },
  { tag: t.brace, color: "var(--series-5)" },
]);

const theme = EditorView.theme({
  "&": { height: "100%", fontSize: "13px", backgroundColor: "var(--surface)", color: "var(--ink)" },
  ".cm-scroller": { fontFamily: 'ui-monospace, "SF Mono", Menlo, Consolas, monospace', lineHeight: "1.5" },
  ".cm-gutters": { backgroundColor: "var(--surface-2)", color: "var(--ink-2)", border: "none" },
  ".cm-activeLine": { backgroundColor: "color-mix(in srgb, var(--accent) 6%, transparent)" },
  ".cm-activeLineGutter": { backgroundColor: "color-mix(in srgb, var(--accent) 10%, transparent)" },
  ".cm-cursor": { borderLeftColor: "var(--ink)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground": {
    backgroundColor: "color-mix(in srgb, var(--accent) 25%, transparent) !important",
  },
  ".cm-tooltip": { backgroundColor: "var(--surface)", color: "var(--ink)", border: "1px solid var(--border)" },
  ".cm-panels": { backgroundColor: "var(--surface-2)", color: "var(--ink)" },
});

export interface CodeEditor {
  /** Shows `diagnostics` (UTF-16 offsets) in the text and the gutter. */
  diagnose(diagnostics: Diagnostic[]): void;
  /** Replaces the whole text, as one undoable change. */
  replace(text: string): void;
  /** Puts the cursor at offset `pos`, scrolled into view, and focuses the editor. */
  jump(pos: number): void;
  /** Returns the line and column (from 1) of offset `pos`. */
  lineCol(pos: number): [number, number];
  destroy(): void;
}

/**
 * Creates an editor in `parent` holding `doc`. Calls `onchange` with the text after every
 * edit, and `onsave` on Ctrl+S / Cmd+S.
 */
export function createEditor(parent: HTMLElement, doc: string, onchange: (text: string) => void, onsave: () => void): CodeEditor {
  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc,
      extensions: [
        lineNumbers(),
        highlightActiveLineGutter(),
        highlightSpecialChars(),
        history(),
        drawSelection(),
        bracketMatching(),
        highlightActiveLine(),
        highlightSelectionMatches(),
        lintGutter(),
        language,
        syntaxHighlighting(highlight),
        indentUnit.of("  "),
        EditorState.tabSize.of(2),
        theme,
        keymap.of([
          { key: "Mod-s", preventDefault: true, run: () => (onsave(), true) },
          ...defaultKeymap,
          ...historyKeymap,
          ...searchKeymap,
          indentWithTab,
        ]),
        EditorView.updateListener.of((u) => u.docChanged && onchange(u.state.doc.toString())),
      ],
    }),
  });
  return {
    diagnose(diagnostics) {
      const n = view.state.doc.length;
      const list = diagnostics.map((d) => ({
        from: Math.min(d.from, n),
        to: Math.min(Math.max(d.to, d.from), n),
        severity: d.severity,
        message: d.message,
      }));
      view.dispatch(setDiagnostics(view.state, list));
    },
    replace(text) {
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
    },
    jump(pos) {
      const p = Math.min(pos, view.state.doc.length);
      view.dispatch({ selection: { anchor: p }, scrollIntoView: true });
      view.focus();
    },
    lineCol(pos) {
      const line = view.state.doc.lineAt(Math.min(pos, view.state.doc.length));
      return [line.number, pos - line.from + 1];
    },
    destroy: () => view.destroy(),
  };
}
