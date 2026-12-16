# Third-party notices

## Rust dependencies

This section is generated for each release by
`cargo about generate about.hbs > THIRD_PARTY_NOTICES.generated.md` and
appended here by the release workflow.

## Fonts (website)

The website under `site/` serves Host Grotesk (Copyright 2023 The Host Grotesk Project Authors, https://github.com/Element-Type/HostGrotesk; the variable font with the weight axis) and JetBrains Mono (Copyright 2020 The JetBrains Mono Project Authors, https://github.com/JetBrains/JetBrainsMono; the variable font with the weight axis) as WOFF2 files in `site/fonts/`, Latin subsets as Google Fonts distributes them, both under the SIL Open Font License 1.1 (https://openfontlicense.org).

## Icons (website)

`site/assets/icons/` holds the marks of the tools the install section names,
each as its source publishes it (the list with sources and licences is
`site/assets/icons/icons-credits.json`). Product names and logos are
trademarks of their owners; they are shown only to name the tools origami
works with.

| Files | Source | Licence |
|---|---|---|
| `homebrew.svg`, `rust.svg`, `visual-studio-code.svg`, `github-actions.svg`, `mcp.svg` | SVG Logos by Gil Barbara (https://github.com/gilbarbara/logos, commit `d6960edc1b73`) | CC0 1.0 |
| `precommit.svg` | vscode-icons (`@iconify-json/vscode-icons` 1.2.30, https://github.com/vscode-icons/vscode-icons), Copyright (c) 2016 Roberto Huertas | MIT |
| `ui-*.svg` | Lucide (`@iconify-json/lucide` 1.2.100, https://lucide.dev), Copyright (c) Lucide Contributors 2022, portions Copyright (c) 2013-2022 Cole Bemis (Feather) | ISC |

The MIT and ISC licences ask that their notice travel with the files:

> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to
> deal in the Software without restriction, including without limitation the
> rights to use, copy, modify, merge, publish, distribute, sublicense, and/or
> sell copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions: The above copyright
> notice and this permission notice shall be included in all copies or
> substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS",
> WITHOUT WARRANTY OF ANY KIND. (MIT)

> Permission to use, copy, modify, and/or distribute this software for any
> purpose with or without fee is hereby granted, provided that the above
> copyright notice and this permission notice appear in all copies. THE
> SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES. (ISC)

## Design system (website)

The rest of `site/assets/` (the layout, motion, UI fragment, ground, effect,
diagram and moment files the pages load) is the frontend kit of the
tasteskill design skill (version 2.5.1), copied unchanged.

## References consulted

origami is an independent implementation. These projects were consulted as
references for statement coverage, test cases and layout conventions:

| Project | Version consulted | License |
|---|---|---|
| abaplint (`@abaplint/core`) | 2.120.112 | MIT |
| ABAP Cleaner | 1.29.2 | Apache-2.0 |

No source code was copied. Data was taken over from ABAP Cleaner; it is
listed in the section "ABAP Cleaner (data)" below. Test inputs taken from
abaplint are listed below with their license. (None so far.)

## ABAP Cleaner (data)

`origami_fix` ships data files taken from ABAP Cleaner
(https://github.com/SAP/abap-cleaner), tag `v1.29.2`, and reads them at
build time. They are licensed under the Apache License 2.0
(`SPDX-License-Identifier: Apache-2.0`), Copyright 2023 SAP SE or an SAP
affiliate company and ABAP cleaner contributors (ABAP Cleaner's
`REUSE.toml`); a copy of the licence is in `LICENSE-APACHE`. These files are
under Apache-2.0 only, not under origami's "MIT OR Apache-2.0"; the
`license` field of `origami_fix` is therefore
`(MIT OR Apache-2.0) AND Apache-2.0`. Each file's
first line, which starts with `#`, repeats the source, the licence, the
copyright and what was changed.

| File in `crates/origami_fix/data/` | Taken from (`com.sap.adt.abapcleaner/resources/`) | Changed |
|---|---|---|
| `abap_cleaner_field_names.txt` | `camel_case_field_names.txt` | the three header lines replaced by the first line |
| `abap_cleaner_typos.tsv` | `frequent_typos_english.txt` | the 106 lines without a correction left out; the first line added |
| `abap_cleaner_view_names.txt` | `camel_case_view_names.txt` | the three header lines replaced by the first line |

The two name tables are read by ABAP-FIX-038 only, and only when
`origami_fix` is built with its feature `cds-names` (the CLI; not the
WebAssembly playground): `crates/origami_fix/build.rs` converts their values
into a binary table that the program embeds.

## Test corpus

The corpus in `corpus/manifest.toml` is fetched at test time and never
redistributed. Each entry records its SPDX license.

## abaplint (test data only, not shipped)

`corpus/catalog/abaplint-*.json` contains example statements extracted from
the abaplint test suite (https://github.com/abaplint/abaplint).

MIT License. Copyright (c) 2015 Lars Hvam.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
