#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Private candidate only. Review corresponding-source completeness before redistribution.
set -euo pipefail
root="$(pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/source" "$root/dist"
git archive HEAD | tar -x -C "$work/source"
cd "$work/source"
mkdir -p .cargo
cargo vendor --locked vendor > .cargo/config.toml
mkdir -p upstream
git clone --quiet https://github.com/CSSLab/maia3.git "$work/upstream"
git -C "$work/upstream" checkout --quiet --detach 1e13597c42d4858b7cfd7cfdae01e297263364b2
git -C "$work/upstream" archive --format=tar.gz -o "$work/source/upstream/maia3-reference.tar.gz" HEAD
curl -fL --retry 3 'https://huggingface.co/UofTCSSLab/Maia3-23M/resolve/51a0145a8178046f7de23119160b136672deeb2b/maia3-23m.pt' -o upstream/maia3-23m.pt
echo 'bce6cd1af5f0399ac7eed33fabb7a6a2ef6193662c2740f262bf93af7bfb3569  upstream/maia3-23m.pt' | sha256sum -c -
# Exact engine source, locked dependencies, upstream reference and checkpoint.
# Runtime is an unmodified MIT distribution; preserve the wheel notices and
# review the matching upstream source/build instructions before publication.
git -C "$root" rev-parse HEAD > ENGINE_COMMIT
tar -czf "$root/dist/maia3-uci-0.1.0-source.tar.gz" .
cd "$root/dist"
sha256sum maia3-uci-0.1.0-source.tar.gz > maia3-uci-0.1.0-source.tar.gz.sha256
