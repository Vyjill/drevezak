// The code editor of the enclosure editor: CodeMirror 6 with a highlighter for the description
// language, completions, parameter hints and hover docs. The language knowledge comes from
// the WASM build through `Assist`; this file only renders it. Imported on demand, so the main
// bundle does not carry it.
import {
  acceptCompletion,
  autocompletion,
  closeBrackets,
  closeBracketsKeymap,
  type Completion,
  type CompletionSource,
  completionKeymap,
} from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, HighlightStyle, indentUnit, StreamLanguage, syntaxHighlighting } from "@codemirror/language";
import { lintGutter, setDiagnostics } from "@codemirror/lint";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import { EditorState, RangeSetBuilder, StateEffect, StateField, type Text } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  drawSelection,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  hoverTooltip,
  keymap,
  lineNumbers,
  showTooltip,
  type Tooltip,
} from "@codemirror/view";
import { tags as t } from "@lezer/highlight";

import type { CompletionItem, Completions, Diagnostic, HoverDoc, SignatureHelp } from "./solver";

/** The language services the editor asks, on the text as it stands; offsets are UTF-16. */
export interface Assist {
  complete(text: string, pos: number): Completions;
  signature(text: string, pos: number): SignatureHelp | null;
  hover(text: string, pos: number): HoverDoc | null;
}

/** Returns `text` as paragraphs (blank lines between them), `code` in backticks set as code. */
function prose(text: string): DocumentFragment {
  const out = document.createDocumentFragment();
  for (const para of text.split(/\n\s*\n/)) {
    if (!para.trim()) continue;
    const p = document.createElement("p");
    para.split("`").forEach((piece, i) => {
      if (i % 2) p.appendChild(document.createElement("code")).textContent = piece;
      else p.append(piece);
    });
    out.append(p);
  }
  return out;
}

function el(tag: string, cls: string, text?: string): HTMLElement {
  const e = document.createElement(tag);
  e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

function docBox(text: string): HTMLElement {
  const box = el("div", "cm-doc");
  box.append(prose(text));
  return box;
}

/** The hover box: the signature or declaration, the current value, the docs. */
function hoverDom(h: HoverDoc): HTMLElement {
  const box = el("div", "cm-doc");
  box.append(el("div", "cm-doc-title", h.title));
  if (h.value) box.append(el("div", "cm-doc-value", `= ${h.value}`));
  box.append(prose(h.doc));
  return box;
}

/** The parameter hints: the call with its active argument stressed, that argument's docs, the call's. */
function signatureDom(s: SignatureHelp): HTMLElement {
  const box = el("div", "cm-doc cm-signature");
  const title = el("div", "cm-doc-title", `${s.name}(`);
  s.args.forEach((a, i) => {
    if (i) title.append(", ");
    title.append(i === s.active ? el("span", "cm-signature-active", a) : a);
  });
  title.append(")");
  box.append(title);
  if (s.arg_doc) box.append(prose(s.arg_doc));
  const doc = el("div", "cm-signature-doc");
  doc.append(prose(s.doc));
  box.append(doc);
  return box;
}

const ICONS: Record<CompletionItem["kind"], string> = {
  keyword: "keyword",
  function: "function",
  param: "variable",
  let: "variable",
  element: "class",
  field: "property",
  unit: "constant",
  argument: "property",
  constant: "constant",
};

/** Inserts a function's name with its parentheses, the cursor between them. */
function applyCall(view: EditorView, c: Completion, from: number, to: number) {
  const open = view.state.sliceDoc(to, to + 1) === "(";
  view.dispatch({
    changes: { from, to, insert: open ? c.label : `${c.label}()` },
    selection: { anchor: from + c.label.length + 1 },
    userEvent: "input.complete",
  });
}

function option(i: CompletionItem): Completion {
  return {
    label: i.label,
    type: ICONS[i.kind],
    detail: i.detail,
    boost: i.boost,
    info: i.doc ? () => docBox(i.doc) : undefined,
    apply: i.kind === "function" ? applyCall : undefined,
  };
}

/** Completions from `assist`: while typing a word or after a `.`, or on Ctrl+Space anywhere. */
function completions(assist: Assist): CompletionSource {
  return (ctx) => {
    const word = ctx.matchBefore(/[\w%]+/);
    if (!ctx.explicit && !word && ctx.state.sliceDoc(ctx.pos - 1, ctx.pos) !== ".") return null;
    const r = assist.complete(ctx.state.doc.toString(), ctx.pos);
    if (!r.items.length) return null;
    return { from: r.from, options: r.items.map(option), validFor: /^[\w%]*$/ };
  };
}

/** Opens (true) or closes (false) the parameter hints. */
const toggleHints = StateEffect.define<boolean>();

/**
 * The parameter hints, as in VS Code: they open when `(` or `,` is typed (or on
 * Ctrl+Shift+Space), follow the cursor through the call's arguments, and close on Esc or
 * when the cursor leaves the call.
 */
function parameterHints(assist: Assist) {
  const tooltip = (state: EditorState): Tooltip | null => {
    const sel = state.selection.main;
    const s = sel.empty ? assist.signature(state.doc.toString(), sel.head) : null;
    return s && { pos: sel.head, above: true, create: () => ({ dom: signatureDom(s) }) };
  };
  return StateField.define<{ open: boolean; tip: Tooltip | null }>({
    create: () => ({ open: false, tip: null }),
    update(value, tr) {
      let open = value.open;
      for (const e of tr.effects) if (e.is(toggleHints)) open = e.value;
      if (tr.isUserEvent("input.type") || tr.isUserEvent("input.complete")) {
        tr.changes.iterChanges((_a, _b, _c, _d, inserted) => {
          if (/[(,]/.test(inserted.toString())) open = true;
        });
      }
      if (!open) return { open, tip: null };
      if (open === value.open && !tr.docChanged && !tr.selection) return value;
      const tip = tooltip(tr.state);
      return { open: tip !== null, tip };
    },
    provide: (f) => showTooltip.from(f, (v) => v.tip),
  });
}

/** Docs of what the pointer rests on, from `assist`. */
function hoverDocs(assist: Assist) {
  return hoverTooltip(
    (view, pos) => {
      const h = assist.hover(view.state.doc.toString(), pos);
      return h && { pos: h.from, end: h.to, above: true, create: () => ({ dom: hoverDom(h) }) };
    },
    { hoverTime: 350 },
  );
}

const DECLARATIONS = new Set([
  "drevezak", "enclosure", "view", "group", "param", "let", "fn", "extrude", "box", "panel", "panels", "wall", "text",
  "bounds", "node", "chamber", "duct", "par", "branch", "radiator", "driver", "vent", "line", "handle", "readout",
  "warn", "preset",
]);
const WORDS = new Set([
  "from", "to", "at", "front", "rear", "volume", "area", "length", "count", "label", "joined", "resistance", "mass",
  "compliance", "along", "normal", "tuned", "panels", "anchor", "in", "step", "moves", "keeping", "on", "else", "if",
  "for", "and", "or", "not", "plan", "fill", "shape", "inner_end", "area_from", "area_to", "closed",
]);
const UNITS = new Set(["mm", "cm", "m", "cm2", "m2", "L", "m3", "Hz", "kHz", "ms", "s", "deg", "rad", "g", "kg", "Pa"]);
const BUILTINS = new Set([
  "pi", "driver", "air", "extrusion", "open", "sqrt", "cbrt", "sin", "cos", "tan", "atan2", "hypot", "abs", "min", "max",
  "clamp", "round", "floor", "ceil", "exp", "log", "sum", "any", "all", "len", "rect", "poly", "path", "segment", "area",
  "length", "mirror", "translate", "duct", "par", "channel", "slot", "helmholtz", "vent_length", "sealed_resonance",
  "inner_end", "outer_end",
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

/** Sets the range whose lines are marked as the linked part, or clears the mark. */
const setMark = StateEffect.define<{ from: number; to: number } | null>();
const markedLine = Decoration.line({ class: "cm-linked" });

/** Returns line decorations over every line of `doc` that `from`..`to` touches. */
function markLines(doc: Text, from: number, to: number): DecorationSet {
  const b = new RangeSetBuilder<Decoration>();
  const first = doc.lineAt(Math.min(from, doc.length)).number;
  const last = doc.lineAt(Math.min(Math.max(to, from), doc.length)).number;
  for (let i = first; i <= last; i++) b.add(doc.line(i).from, doc.line(i).from, markedLine);
  return b.finish();
}

const marked = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(deco, tr) {
    let out = deco.map(tr.changes);
    for (const e of tr.effects) {
      if (e.is(setMark)) out = e.value ? markLines(tr.state.doc, e.value.from, e.value.to) : Decoration.none;
    }
    return out;
  },
  provide: (f) => EditorView.decorations.from(f),
});

const MONO = 'ui-monospace, "SF Mono", Menlo, Consolas, monospace';

const theme = EditorView.theme({
  "&": { height: "100%", fontSize: "13px", backgroundColor: "var(--surface)", color: "var(--ink)" },
  ".cm-scroller": { fontFamily: MONO, lineHeight: "1.5" },
  ".cm-gutters": { backgroundColor: "var(--surface-2)", color: "var(--ink-2)", border: "none" },
  ".cm-activeLine": { backgroundColor: "color-mix(in srgb, var(--accent) 6%, transparent)" },
  ".cm-activeLineGutter": { backgroundColor: "color-mix(in srgb, var(--accent) 10%, transparent)" },
  ".cm-linked": { boxShadow: "inset 3px 0 var(--accent)", backgroundColor: "color-mix(in srgb, var(--accent) 9%, transparent)" },
  ".cm-cursor": { borderLeftColor: "var(--ink)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground": {
    backgroundColor: "color-mix(in srgb, var(--accent) 25%, transparent) !important",
  },
  ".cm-tooltip": { backgroundColor: "var(--surface)", color: "var(--ink)", border: "1px solid var(--border)" },
  ".cm-doc": { maxWidth: "460px", padding: "6px 9px", fontSize: "12px", lineHeight: "1.45", fontFamily: "var(--font)" },
  ".cm-doc p": { margin: "4px 0 0" },
  ".cm-doc code, .cm-doc-title, .cm-doc-value": { fontFamily: MONO },
  ".cm-doc code": { backgroundColor: "var(--surface-2)", padding: "0 3px", borderRadius: "3px" },
  ".cm-doc-title": { whiteSpace: "pre-wrap", fontWeight: "600" },
  ".cm-doc-value": { color: "var(--accent)", marginTop: "2px" },
  ".cm-signature-active": { color: "var(--accent)", textDecoration: "underline" },
  ".cm-signature-doc": { color: "var(--ink-2)", borderTop: "1px solid var(--border)", marginTop: "5px" },
  ".cm-tooltip.cm-tooltip-autocomplete > ul": { fontFamily: MONO, maxWidth: "560px" },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li[aria-selected]": { backgroundColor: "var(--accent)", color: "#fff" },
  ".cm-completionDetail": { color: "var(--ink-2)", fontStyle: "normal", marginLeft: "0.8em" },
  "li[aria-selected] .cm-completionDetail": { color: "inherit", opacity: "0.85" },
  ".cm-completionInfo": { padding: "0" },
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
  /** Marks the lines of `range` (UTF-16 offsets) as the part linked to the preview; null clears it. */
  mark(range: { from: number; to: number } | null): void;
  destroy(): void;
}

export interface EditorHooks {
  /** Called with the text after every edit. */
  onchange: (text: string) => void;
  /** Called with the cursor's offset whenever it moves. */
  oncursor: (pos: number) => void;
  /** Called on Ctrl+S / Cmd+S. */
  onsave: () => void;
  /** Gives the completions, parameter hints and hover docs. */
  assist: Assist;
}

/** Creates an editor in `parent` holding `doc`, reporting to `hooks`. */
export function createEditor(parent: HTMLElement, doc: string, hooks: EditorHooks): CodeEditor {
  const { onchange, oncursor, onsave, assist } = hooks;
  const hints = parameterHints(assist);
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
        closeBrackets(),
        autocompletion({ override: [completions(assist)], icons: true }),
        hints,
        hoverDocs(assist),
        keymap.of([
          { key: "Mod-s", preventDefault: true, run: () => (onsave(), true) },
          { key: "Mod-Shift-Space", run: (v) => (v.dispatch({ effects: toggleHints.of(true) }), true) },
          { key: "Tab", run: acceptCompletion },
          ...closeBracketsKeymap,
          ...completionKeymap,
          {
            key: "Escape",
            run: (v) => v.state.field(hints).open && (v.dispatch({ effects: toggleHints.of(false) }), true),
          },
          ...defaultKeymap,
          ...historyKeymap,
          ...searchKeymap,
          indentWithTab,
        ]),
        marked,
        EditorView.updateListener.of((u) => {
          if (u.docChanged) onchange(u.state.doc.toString());
          if (u.docChanged || u.selectionSet) oncursor(u.state.selection.main.head);
        }),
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
    mark(range) {
      view.dispatch({ effects: setMark.of(range) });
    },
    destroy: () => view.destroy(),
  };
}
