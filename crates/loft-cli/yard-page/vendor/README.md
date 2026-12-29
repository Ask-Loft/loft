# Mermaid, as the Yard page draws its diagrams with it

- Release: Mermaid 11.17.2, MIT, Copyright (c) 2014 - 2022 Knut Sveidqvist (`mermaid.LICENSE`).
- Source: `package/dist/mermaid.min.js` of <https://registry.npmjs.org/mermaid/-/mermaid-11.17.2.tgz>.
- SHA-256 of that file before compression: `581ed7d74bd9048d0e3a91363927d72ef22942d7722546b27f7cc29e35390eb8`.
- Kept here compressed, as `mermaid.min.js.gz` (`gzip -9 -n`); `loft yard serve` serves it at
  `vendor/mermaid.min.js` with `Content-Encoding: gzip`, and the page loads it only when it
  draws a diagram.

`scripts/vendor-mermaid.sh` writes both files from the registry. To move to another release,
change the version there and here, run it, record the new digest here, and follow the last
section.

# ELK, as the Yard page lays its flowcharts out with it

- Release: elkjs 0.12.1, the Eclipse Layout Kernel compiled to JavaScript,
  Copyright (c) 2017, 2021 Kiel University and others, used under the Eclipse Public License 2.0
  (`elk.LICENSE`); elkjs is offered under EPL-2.0 or GPL-3.0-or-later.
- Source: `package/lib/elk.bundled.js` of <https://registry.npmjs.org/elkjs/-/elkjs-0.12.1.tgz>,
  the build that runs in the page's own thread, with no worker.
- SHA-256 of that file before compression: `b1032b7cfd2a57c54c6f0e8369d7665e19a579954f7cd20a6dae28f1912ea0d7`.
- Kept here compressed, as `elk.bundled.js.gz` (`gzip -9 -n`); `loft yard serve` serves it at
  `vendor/elk.bundled.js` with `Content-Encoding: gzip`, and the page loads it only when it
  draws a flowchart.
- Source code: <https://github.com/kieler/elkjs/tree/0.12.1>, built from the release 0.12.1 of the
  Eclipse Layout Kernel, <https://github.com/eclipse-elk/elk/tree/v0.12.1>, as elkjs's release
  notes say. `NOTICE` says where to get it, as the Eclipse Public License asks of whoever
  distributes the compiled script.
- Compiled in, as elkjs's `build.gradle` names them, with none of their notices kept: Guava 31.1
  and the runtime of GWT 2.13.0, under the Apache License 2.0; EMF for GWT 2.12.4, under the
  Eclipse Public License 1.0, whose source code is the sources jars
  <https://repo1.maven.org/maven2/com/genmymodel/emf/gwt/emf-common/2.12.4/emf-common-2.12.4-sources.jar>
  and
  <https://repo1.maven.org/maven2/com/genmymodel/emf/gwt/emf-ecore/2.12.4/emf-ecore-2.12.4-sources.jar>;
  Xtext's Xbase library 2.36.0, under the Eclipse Public License 2.0, whose source code is
  <https://github.com/eclipse-xtext/xtext/tree/v2.36.0>.

`scripts/vendor-elk.sh` writes both files from the registry. To move to another release, change
the version there and here, the addresses of the source code and the libraries compiled in
included, run it, record the new digest here, and follow the last section.

# Inter, as the Yard page sets its text in it

- Release: Inter, font version v20, as `@fontsource-variable/inter` 5.3.0 ships it, SIL Open Font License 1.1,
  Copyright 2016 The Inter Project Authors (`inter.LICENSE`).
- Source: `files/inter-latin-wght-normal.woff2` of
  <https://registry.npmjs.org/@fontsource-variable/inter/-/inter-5.3.0.tgz>, the Latin subset
  with every weight from 100 to 900.
- SHA-256: `3100e775e8616cd2611beecfa23a4263d7037586789b43f035236a2e6fbd4c62`.
- Kept here as `inter-latin.woff2`; `yard.css` names it in its `@font-face`, and the page falls
  back to the system's sans-serif for any character outside the subset.

To move to another release, replace both files from the package, change the release and record
the new digest here, and follow the last section.

# Each work in `NOTICE`

Every file here but this README is a work that `loft` embeds or the license beside it. The table
`WORKS` of `crates/loft-cli/tests/release/notice.rs` lists each work with its license, the release
and the copyright recorded here, the package it comes from, the script that vendors it and where
its source code is; the table `COMPILED_IN` beside it lists the libraries compiled into ELK's
script. The repository's `NOTICE` names each work by that release and copyright, holds its license
whole and says where to get the source code that the Eclipse Public License asks for. After a work
moves to another release, or a new one comes here, change `NOTICE` and those tables, then run
`cargo nextest run -p loft-cli release::notice`. It fails on a file that git keeps here and the
table does not list, on a library that ELK's script names and `COMPILED_IN` does not, and until the
tables, this README, `NOTICE` and the vendoring scripts agree.
