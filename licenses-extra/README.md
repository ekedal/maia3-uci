# Supplemental dependency licenses

Some registry archives omit license texts contained in their upstream source
repositories. These files supplement the exact locked crate versions; they
do not modify the crates or change their licenses.

- **shakmaty 0.29.4 (GPL-3.0-or-later):** [original COPYING](https://github.com/niklasf/shakmaty/blob/a26c4866173715eec45c6412a83337e364518d47/COPYING), from the `shakmaty-0.29.4` tag. Upstream Git blob: `94a9ed024d3859793618152ea559a168bbcbb5e2`. The GPLv3 text is preserved verbatim.

The release packaging and CI audit require this supplemental text for the
locked version and reject missing license files. Review provenance and
applicable terms whenever changing a dependency or adding an override.
