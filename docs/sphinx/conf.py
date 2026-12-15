"""Sphinx configuration of the drevezak user manual.

scripts/build-docs.mjs (make docs) builds it into app/public/docs, where the app serves it
and its Documentation button opens it. Pages are MyST Markdown. The pages in _generated/ are
written by `cargo test` from the Rust sources and included by the hand-written ones.

The pages under math/ are notebooks (MyST-NB text notebooks): every build runs their code
cells and shows the outputs. They read _generated/math/*.json, the app's own numbers, which
the WASM Node test manual.test.mjs writes. Their formulas need MathJax, served from
node_modules (installed by build-docs.mjs), never from a CDN: the desktop app runs offline.
"""

import json
import os
import re
from pathlib import Path

from pygments.lexer import RegexLexer, bygroups, include, words
from pygments.token import Comment, Keyword, Name, Number, Operator, Punctuation, String, Whitespace

HERE = Path(__file__).parent
MATHJAX = HERE / "node_modules" / "mathjax" / "es5" / "tex-svg-full.js"

project = "drevezak"
html_title = "drevezak"
language = "en"

extensions = ["myst_nb"]
myst_enable_extensions = ["colon_fence", "deflist", "dollarmath", "amsmath"]
myst_heading_anchors = 3
# no inline MathJax configuration: the desktop shell's CSP takes scripts from files only
myst_update_mathjax = False
exclude_patterns = ["_build", ".venv", "_generated", "node_modules", "requirements.txt", "theme-licences.txt"]
suppress_warnings = ["myst.header"]

# notebooks: run on every build of their page, a failing cell fails the build
nb_execution_mode = "force"
nb_execution_timeout = 300
nb_execution_raise_on_error = True
nb_execution_show_tb = True
nb_merge_streams = True
nb_ipywidgets_js = {}
nb_render_markdown_format = "myst"

# the kernels get a profile of their own: no personal IPython start-up files, and quiet (ipykernel
# warns that its sockets, local ones here, are not encrypted)
_ipython = HERE / "_build" / "ipython"
(_ipython / "profile_default").mkdir(parents=True, exist_ok=True)
(_ipython / "profile_default" / "ipython_kernel_config.py").write_text('c.IPKernelApp.log_level = "ERROR"\n')
os.environ["IPYTHONDIR"] = str(_ipython)

if not MATHJAX.is_file():
    raise RuntimeError(f"{MATHJAX} is missing: build the manual with `make docs`, which installs it")
mathjax_path = MATHJAX.name

# PyData theme: the sections (the root toctree's entries) in the top bar, each one's pages on the
# left, the page's headings on the right
html_theme = "pydata_sphinx_theme"
html_static_path = ["_static", str(MATHJAX)]
html_css_files = ["manual.css"]
html_favicon = "../../app/public/icon.svg"
html_logo = "../../app/public/icon.svg"
# the app ships the HTML: no page sources, no copyright line (MIT-0)
html_copy_source = False
html_show_sourcelink = False
html_show_copyright = False
html_sidebars = {"index": []}  # the home page's sections are in the top bar
html_context = {"default_mode": "auto"}  # light or dark as the system is, until the reader picks
html_theme_options = {
    "logo": {"text": "drevezak"},
    "navbar_align": "left",
    "header_links_before_dropdown": 7,
    "navigation_with_keys": True,
    "show_toc_level": 2,
    "secondary_sidebar_items": ["page-toc"],
}


def _dvz_lexer() -> type[RegexLexer]:
    """Returns a Pygments lexer for the enclosure language, coloured as the app's editor does:
    declarations at column 0, words, built-ins, numbers with their units, strings with their
    {…} values, ## doc comments. The word lists come from _generated/dvz-words.json."""
    w = json.loads((Path(__file__).parent / "_generated" / "dvz-words.json").read_text(encoding="utf-8"))
    units = "|".join(sorted((u for u in w["units"] if u != "%"), key=len, reverse=True))

    class DvzLexer(RegexLexer):
        name = "drevezak"
        aliases = ["dvz"]
        filenames = ["*.dvz"]
        tokens = {
            "root": [
                (r"##.*$", Comment.Special),
                (r"#.*$", Comment.Single),
                (r'"', String, "string"),
                (rf"(\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)(\s*)((?:{units})\b|%)?", bygroups(Number, Whitespace, Name.Constant)),
                (r"^(" + "|".join(w["declarations"]) + r")\b", Keyword.Declaration),
                include("expression"),
            ],
            "expression": [
                (words(("true", "false"), suffix=r"\b"), Keyword.Constant),
                (words(w["words"], suffix=r"\b"), Keyword),
                (words(w["builtins"], suffix=r"\b"), Name.Builtin),
                (r"[A-Za-z_]\w*", Name),
                (r"->|\*\*|\.\.|[-+*/<>=!]=?", Operator),
                (r"[()\[\]{},.:]", Punctuation),
                (r"\s+", Whitespace),
            ],
            "string": [
                (r'"', String, "#pop"),
                (r"\{", String.Interpol, "value"),
                (r'[^"{\\]+|\\.', String),
            ],
            "value": [
                (r"\}", String.Interpol, "#pop"),
                (r"(\d+(?:\.\d+)?)", Number),
                include("expression"),
            ],
        }

    return DvzLexer


def _note_data(app, docname: str, source: list[str]) -> None:
    """Makes page `docname` depend on each _generated/ data file its `source` names, so that
    an incremental build reruns a notebook whose data changed."""
    for name in set(re.findall(r"_generated/[\w/.-]+\.json", source[0])):
        app.env.note_dependency(str(HERE / name))


def setup(app):
    app.add_lexer("dvz", _dvz_lexer())
    app.connect("source-read", _note_data)
