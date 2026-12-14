# origami: visual design

The visual language for the website, the README, the diagrams and the VS Code
extension. Everything serves one idea:

> **Every line break is a fold.** origami takes a long line of ABAP and folds
> it into shape, and it can say why it folded where it did.

The website (`site/`) is built with a design system copied to `site/assets/`
(the tasteskill frontend kit: `system.css`, `system.js`, the motion layer,
the hero layouts, the UI fragments, the grounds, the diagrams and the scroll
moments), loaded as plain files; `site/style.css` holds what is origami's own:
the fonts, the palette, the code colours and the CSS inside the code windows.
The README and its diagrams keep the Tokyo Night palette (below, under Logo
and Where it applies).

## Audience and job

* **Who:** ABAP developers and SAP teams; many work in ADT for Eclipse or
  VS Code, review in abapGit, and are wary of tools that touch their code.
* **What the page has to do:** show in five seconds what origami does to real
  ABAP, prove that formatting changes only the layout and that `origami fix`
  rewrites only with the rules you list, each rewrite checked, and get it
  installed (Homebrew, Cargo, VS Code, CI, agents).

## Color (website)

Dark throughout: the page ground, one section on the surface ground (the speed
section) and a footer a step darker than the page. The frames that hold UI (the
install screens, the comparison page's rule list and differences) sit on the
surface with a 1px hairline, and the window inside each is one step lighter
than its frame. The one lit picture on each page is the painted ground behind
the hero's window, in a dusk blue. Blue marks what origami adds (a broken line,
a note, the margin); red marks what it changes or removes.

| Token (`site/style.css`) | Value | Use |
|---|---|---|
| `--p-bg` | `#0A0D14` | the page ground |
| `--p-surface` | `#131824` | cards, the rule picker, the speed section's ground, the frames that hold UI |
| `--p-ink` | `#E9EDF3` | text and headlines |
| `--p-muted` | `#8891A1` | labels and the grey second sentence of a heading |
| `--p-accent`, `--p-action` | `#5AB9FC` | the primary button, focus, links in state, the margin |
| `--p-surface` + 0.05 OKLCH lightness | about `#1E2430` | the windows inside those frames (the fragment surface of a dark card) |
| hero painting (`data-fx-palette`) | `#3D506A`, accent `#8EADCF` | the dusk behind the hero's window on both pages, still lit 3:1 against the page |
| `--code-bg` | `#0E121B` | the code windows (hero, playground, fragments) |
| `--code-kw` | `#73DACA` | keywords |
| `--code-str` | `#9ECE6A` | strings |
| `--code-num` | `#FF9E64` | numbers |
| `--code-com` | `#8891A1` | comments |
| `--code-add` | `#5AB9FC` | lines origami breaks or adds, notes, rule IDs, the margin |
| `--code-del` | `#F7768E` | lines origami changes, errors |
| `--code-warn` | `#E0AF68` | kept as written (W001), rewritten lines in Fix mode, warnings |

Rules: no violet or lavender anywhere in the site's own design (the logo keeps
its own facets); accents carry meaning and never fill large areas; syntax
colours appear only in code; body text is the ink at 7:1 or more, grey only
for labels.

## Type (website)

Two families, both variable, self-hosted as Latin WOFF2 in `site/fonts/` (SIL
OFL 1.1, see `THIRD_PARTY_NOTICES.md`) and preloaded; the page's
Content-Security-Policy allows no font from another host:

* **Host Grotesk** (400–700) for everything that is read: headlines at 500
  with tight tracking (−0.035em, −0.04em for the largest), text at 400 and
  500.
* **JetBrains Mono** (400–500) for code, commands and rule IDs, 12.5px in the
  windows. Ligatures are off on the whole page, so `=>`, `->` and `--` stay
  the characters ABAP and the command line have.

Sizes come from the design system: the hero's h1 72px (40 on a phone), h2 48
(30), card titles 18–20, body 16, labels 13. Sentence case everywhere.

## Layout (website)

One section per screen: the hero fills the first screen, every other section
is exactly one or two screens tall (`--h`), its heading 120px under its top,
on one 1280px column with 80px margins (48 on a tablet, 24 on a phone) and a
12-column grid. Splits put the words on five columns and the picture from
column seven.

| Section | Layout | Picture |
|---|---|---|
| hero | centred headline with the crane inline, lead, two buttons | the code window on the painterly ground: the sample as written beside the same class folded by `origami.wasm` at width 72, with the draggable margin |
| `#playground` | head row, then the app frame across the column | the playground: settings bar, mode bar (Format, Fix), your code beside the formatted result, the status line |
| `#layout-only` | one statement set very large | the words themselves |
| `#features` | two screens of two cards each | `origami --review` as a diff with Apply, the token check as a diagram, `--changed main` as a code pane, the `[fix]` rules as switches |
| `#speed` | text left, chart right, on the surface ground | the latency table with log bars and "Measure in this browser" |
| `#install` | tabs left, the screen of the chosen tab right | the command or file for each way to install, with the tool's real logo on its tab |
| `#faq` | heading left, five questions open on the right | none |
| footer | the close (the brand line and one full-width button) and the directory, a step darker than the page | none |

## Components (website)

* **Nav:** fixed, opaque, 72px, the lockup on the left line, five words in
  the middle, GitHub and "Install origami" on the right; a sheet on a phone.
* **Buttons:** one primary (cornflower, sharp corners) and one outlined
  secondary; the close's button runs the full column.
* **Code windows:** `--code-bg`, a 1px edge, three dots, file tabs; the hero
  and the playground are windows, the cards hold the design system's
  fragments (diff, code, switches) on a still mesh ground.
* **Playground:** settings as segmented controls, Format and Fix in a second
  bar, the rule picker floating over the panes, line notes with rule links
  under the lines they explain; on a phone the two panes become tabs.
* **Chart:** a real table on a dark panel; one blue bar (origami as a new
  process, or the visitor's own measured row).

## Logo

A paper crane as a low-poly model: seven flat facets, each one a fold. Every
edge runs at a multiple of 15°, so the crane looks constructed, not drawn. The
facets take three roles: `--ink`, `--valley` and `--crease`, each in its
theme's value. Between the facets runs a gap (the folds): 5 units on the
256-unit canvas in the light files, 6 units in the dark and white files,
because light shapes on a dark ground look larger and would close the gaps.
The head joins the neck without a gap. The outline has no stroke. Wordmark:
"origami" in Schibsted Grotesk 800, lower case, tracking −0.02em, set as paths
(SIL Open Font License, which allows logo use).

### Files

All in `docs/assets/`. Light files go on light grounds, `-dark` files on dark
grounds.

| File | Use |
| --- | --- |
| `logo.svg`, `logo-dark.svg` | the mark, 48px and up |
| `logo-small.svg`, `logo-small-dark.svg` | 32px and below: no gaps, larger in the canvas (site header) |
| `logo-lockup.svg`, `logo-lockup-dark.svg` | mark and wordmark side by side (README header) |
| `logo-lockup-stacked.svg`, `logo-lockup-stacked-dark.svg` | mark over the wordmark, for square spaces |
| `logo-wordmark.svg`, `logo-wordmark-dark.svg` | the wordmark alone, where the mark is already on screen |
| `logo-mono.svg`, `logo-white.svg` | one color: `--ink` (light) and white, e.g. on `--valley` |
| `logo-tile.svg` | the dark mark on a `--sheet` (dark) tile, filling 85% of its width: VS Code Marketplace icon, app icon |
| `favicon.svg` | the small cut; switches to the dark tones with the browser |

The PNG icons (`editors/vscode/icon.png` at 256px,
`docs/assets/apple-touch-icon.png` at 180px, without rounded corners because
iOS rounds them) are rendered from the tile. The social preview
(`docs/assets/social-preview.png`, from `site/og/og.html`) uses the dark theme.

### Colors

| Facet | Light (Tokyo Night Light) | Dark (Tokyo Night) |
| --- | --- | --- |
| neck, body right | `#343B58` · RGB 52 59 88 | `#C0CAF5` · RGB 192 202 245 |
| head, body left, wing back | `#34548A` · RGB 52 84 138 | `#7AA2F7` · RGB 122 162 247 |
| wing front, tail | `#A8AAB6` · RGB 168 170 182 | `#3B4261` · RGB 59 66 97 |
| tile | – | `#1A1B26` |

The logo is made for screens. For print, use `logo-mono.svg` and a CMYK
proof; a straight conversion of `#343B58` is C41 M33 Y0 K65.

### Rules

* **Clear space:** keep a quarter of the mark's height free on every side
  (for lockups: a quarter of the lockup's height).
* **Minimum size:** `logo.svg` 48px wide; `logo-small.svg` 16px; horizontal
  lockup 24px high.
* **Lockup spacing:** the gap between mark and wordmark is a third of the
  lockup's height; do not set the wordmark in live text next to the mark.
* **Backgrounds:** light files on `--paper`, `--sheet` or white; dark files on
  `--paper`/`--sheet` dark or GitHub's dark background; `logo-white.svg` on
  `--valley` or photos. The light files on `--valley` lose their blue facets.
* **Don't:** recolor single facets, add outlines, shadows or gradients, rotate
  or mirror the crane, close the gaps in the large files, or put the dark
  files on a light ground (the `--crease` facets disappear).

### In use

![The logo on a GitHub README, as an app icon, in a website header, next to a terminal, as a sticker and as a social profile](assets/logo-in-use.webp)

## Imagery (website)

No photographs. The pictures are the product itself (code windows, the
playground, the chart) and one painted ground behind the hero's window
(`painterly-landscape` in a dusk blue, still).

| File (`docs/assets/`) | Use |
|---|---|
| `social-preview.png` | the link preview, 1280×640, rendered from `site/og/og.html` with a headless browser: the h1, the two commands and real `--review` output on the site's palette and type |
| `paper-fibre.webp` | 512px greyscale paper grain; no longer on the website |
| `photos/*.webp` | earlier photographs of a paper crane; no longer on the website |

The grain and the earlier photographs were generated with Nano Banana Pro
(Gemini 3 Pro Image). Keep source files out of the repository; commit WebP
under 80 KB each.

## Motion (website)

Three layers, nothing else:

* **The hero's entrance**, once on load: the headline rises line by line,
  the lead and buttons follow, the window settles (about 1.1 s).
* **The hero's loop:** the margin moves from 72 to 56 columns and back while
  the class folds again live (about 3.5 s a cycle, a pause button in the
  frame's corner); a drag, an arrow key or the focus on the margin stops it.
  Still on a phone and under reduced motion.
* **Two scroll moments**, each inside its own section: the statement's
  letters fly into their line (`letters-assemble`), and the speed band on the
  surface ground opens out of an inset panel (`iris-opens`).
* **Hover and press** on every button, link and tab; the first card's diff
  presses Apply once a cycle, the other fragments hold their finished
  picture.

Nothing fades in on scroll. Under reduced motion and without scripting
everything stands in its finished state, with the formatted code written
into the page at build time.

## Voice

Plain, specific, calm. Say what origami does to the code ("puts each
parameter on its own line when the call is too long"), not how good it is.
Numbers are measured and linked to their source; the page shows the
published ones and measures nothing it does not say it measured. No
exclamation marks.

## Where it applies

* **Website (`site/`):** `index.html` and `abap-cleaner.html` (generated by
  `scripts/abap-cleaner-compare/build.py`), sharing the head, the nav, the
  footer, `style.css`, `head.js` and the design system in `assets/`.
* **Formatted code on the website:** every formatted line comes from
  origami. The samples live in `site/samples/` (the hero's class and its
  `origami.toml`) and `site/samples.js` (the playground's examples).
  `site/build.sh` runs `site/fill.mjs`, which formats them with the freshly
  built `origami.wasm` and writes the views the page shows without scripting
  (the hero, the review card, the `--changed` card, the playground's first
  example); with scripting the page computes the hero and the playground
  live.
* **README:** logo, one sentence, badges, the animated terminal (light and
  dark), diagrams in light and dark SVG.
* **Diagrams:** the benchmark charts and `pipeline*.svg` in the Tokyo Night
  palette (light and dark SVG).
