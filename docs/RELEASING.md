# Releasing writemorebetter

Releases are cut by the repository owner (`cmlarsen`) from `main` with the **Release**
workflow. There is no tag-push trigger on purpose: the released XCFramework `url` and
`checksum` have to sit as literals inside the tagged commit's `Package.swift`, so the commit
cannot already exist when the tag is created. The workflow rewrites them, tags and releases.

Tags are plain `X.Y.Z` (no leading `v`), matching the tag style SwiftPM needs for the
binary target URL.

## What a release publishes

| Asset | Built from |
|---|---|
| `writemorebetter-data-<version>.zip` | `scripts/build-data.sh` on ubuntu-latest — the two LGPL-2.1 data binaries (`en_tokenizer.bin`, `en_rules.bin`) with `SHA256SUMS`, `README.md` and `LICENSE-LGPL-2.1.txt` |
| `WriteMoreBetterFFI.xcframework.zip` | `scripts/build-xcframework.sh` on macos-15 — the SwiftPM binary target |
| `writemorebetter-web-<version>.zip` | the `wasm` crate on ubuntu-24.04 — `wasm-bindgen --target web` output (`writemorebetter_wasm.js`, `writemorebetter_wasm_bg.wasm`) shrunk with `wasm-opt -Oz`, for browsers and Web Workers; it loads the data zip's binaries at runtime |
| `WriteMoreBetter.<version>.nupkg` | `.github/workflows/dotnet.yml` (called by the Release workflow) — the `net8.0` .NET binding compiled from the committed uniffi-bindgen-cs C#, with the `writemorebetter-swift` cdylib under `runtimes/<rid>/native/` for `win-x64` and `win-arm64` (windows-2025 and windows-11-arm, MSVC, static CRT), `osx-arm64` (macos-15) and `linux-x64` (ubuntu-22.04) |
| `writemorebetter-dotnet-<version>.zip` | the same job — `bindings/writemorebetter_swift.cs` (the generated C#), `runtimes/<rid>/native/*` for every RID, `NOTICE`, `LICENSE-MIT`, `LICENSE-APACHE` and `licenses/` |
| `SHA256SUMS` | sha256 of the five archives (the four zips and the nupkg) |

Every build uses the same pinned Rust toolchain (`1.99.0`) and runs `--locked` against the
committed `Cargo.lock`; both are inputs to the reproducible artifacts. The data binaries are **not** inside the XCFramework or web zip: the
checker loads them from disk (or, on the web, from bytes the page fetches), so an app ships
them as resources. The web build's wasm-bindgen CLI version is read from
`Cargo.lock`, because it has to match the `wasm-bindgen` crate exactly, and binaryen is pinned
in the workflow.

## Before you start

1. Put the release date in `CHANGELOG.md`'s `# <version>` section (for example
   `# 0.7.0 (2026-10-12)`) and merge it to `main` **before** dispatching. The release notes
   are that section verbatim, and the run fails if the version's section is missing.
2. Every workspace crate that ships together — `nlprule`, `build`, `swift`
   (`writemorebetter-swift`), `wasm` and `python` (`writemorebetter-python`, whose version is
   the Python package's) — must already be at `<version>` on `main`. (`srx` is versioned
   independently.) The run fails on a mismatch.
3. The tag `<version>` must not exist yet. The run fails if it does.
4. Dispatch from `main`. A real release refuses to run from any other ref, because the tag
   is placed on the exact commit that was built; a dry run may come from a branch (see
   below).

## Run it

Dispatch the workflow from `main` with `dry_run=false`:

```sh
gh workflow run release.yml --repo cmlarsen/writemorebetter --ref main \
  -f version=0.7.0 -f dry_run=false
gh run watch --repo cmlarsen/writemorebetter --exit-status
```

The `publish` job waits for every other job: the data build, the XCFramework build, the web
build (which smoke-tests the optimized `.wasm` against the release's data and checks it answers
exactly like the unoptimized one, see `wasm/web-smoke.mjs`) and the **Consumer check**, which resolves the package as a git dependency the way an app does and runs
a tiny app that loads the data and calls `check`. If any of them fails, nothing is committed,
tagged or published; fix the cause and dispatch again.

The **.NET** jobs (`.github/workflows/dotnet.yml`, also run by CI on PRs that touch the
binding) build the cdylib for each RID with `scripts/build-dotnet.sh native <rid>`; the
`linux-x64` leg also regenerates the C# with uniffi-bindgen-cs `v0.12.0+v0.32.0`
(`scripts/build-dotnet.sh bindings`) and fails if it differs from the committed
`dotnet/WriteMoreBetter/Generated/`. `scripts/build-dotnet.sh pack` then packs the nupkg and the
zip, and the smoke test (`dotnet/WriteMoreBetter.Tests`, xUnit) restores the nupkg from a local
folder the way an app does and checks a paragraph against the release's data on win-x64,
win-arm64, osx-arm64 and linux-x64: a known LanguageTool hit at the right UTF-16 offsets after
an emoji, curly quotes, an em dash, an ellipsis and U+2028.

A dry run (`-f dry_run=true`) builds everything and uploads the archives (data, XCFramework,
web and `writemorebetter-dotnet-<version>`, which holds the .NET zip and nupkg) as workflow
artifacts without committing, tagging or publishing. It is only needed to rehearse a change to
`release.yml` itself, and may be dispatched from a branch (`--ref <branch>`); a real release
refuses to run from anything but `main`.

## What the release run commits and tags

The `publish` job, only when `dry_run` is false:

1. checks out `github.sha` — the commit the run was dispatched from (main's tip),
2. rewrites the binary-target `url` literal in `Package.swift` to the release asset URL
   (`…/releases/download/<version>/WriteMoreBetterFFI.xcframework.zip`) and the `checksum`
   literal to the SwiftPM checksum (`swift package compute-checksum` of the zip),
3. commits it as `writemorebetter release bot <release-bot@users.noreply.github.com>`,
4. pushes that commit to `main` — if `main` moved while the artifacts were being built the
   push is rejected (non-fast-forward) and nothing is tagged or released,
5. tags the commit `<version>` and pushes the tag,
6. creates the GitHub release on the tag with the four zips, the nupkg, `SHA256SUMS`, `NOTICE`
   and the changelog section as the notes.

The XCFramework, data, web and .NET zips (and the nupkg) all carry `NOTICE` and the third-party license texts
(`licenses/`, copied from `style/data/licenses/`, including `cmudict.txt`, `varcon.txt` and
`WordNet-LICENSE`) at their root, next to the XCFramework, the data binaries, the web build's
two files or the .NET binding. The CMUdict, VarCon and WordNet licenses require binary redistributions to reproduce
their notices in materials provided with the distribution, and the XCFramework, the web
build and the .NET native libraries compile in the style crate's CMUdict, regional-spelling, emotion, hidden-verbs and filler
tables. SwiftPM ignores the extra files when it resolves the binary target.

## Python packages

The Python package is not released yet: the Release workflow neither builds nor uploads it
(the PyPI upload was removed after 0.13.0, the wheel build after 0.14.0), and CI does not build
it on PRs or main. Run the **Python** workflow by hand (Actions → Python → Run workflow) for
wheels and an sdist, as `python-wheels-*` and `python-sdist` artifacts.

So a release is exactly one commit on `main` that points `Package.swift` at the new asset,
plus the tag and the release pointing at it.

## Verify the published checksum

The app's binary target is verified by SwiftPM against the `checksum` literal in
`Package.swift`, but you can check the published asset by hand:

```sh
gh release download 0.7.0 --repo cmlarsen/writemorebetter -p WriteMoreBetterFFI.xcframework.zip
swift package compute-checksum WriteMoreBetterFFI.xcframework.zip   # must equal Package.swift's checksum
shasum -a 256 WriteMoreBetterFFI.xcframework.zip                    # must equal the SHA256SUMS entry
```

The .NET assets are checked the same way: `shasum -a 256 WriteMoreBetter.0.7.0.nupkg
writemorebetter-dotnet-0.7.0.zip` must equal their `SHA256SUMS` entries.

`swift package compute-checksum` is the authority for `Package.swift`'s checksum; `SHA256SUMS`
is the plain-file digest printed next to the assets.

## Roll back a bad release

Delete the release and the tag, then fix and re-tag at a new commit:

```sh
gh release delete 0.7.0 --repo cmlarsen/writemorebetter --yes
git push origin :refs/tags/0.7.0            # delete the tag
gh run view <the publish run>               # note the Package.swift commit; revert or fix it on main
```

**Never move a published tag.** SwiftPM pins a resolved binary target by URL and checksum,
so a tag that is re-pointed at a different commit would leave `Package.swift` and the asset
disagreeing. Delete the bad tag and cut a new version instead. Because the rollback leaves
`main`'s `Package.swift` pointing at the deleted asset, follow up with a commit that restores
the previous URL and checksum (or the next version's) before anyone resolves the package from
`main`.
