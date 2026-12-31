## Changelog

## Unreleased

- **Changed:** system fonts are now scanned once per OS process instead of on every compile. The scan parses every installed font, so the saving depends on how many there are: after the first compile, a one-line document went from 118ms to under 1ms on a Mac with about 400 font files, and from 3.3ms to 0.5ms in a Linux container with 8. With many fonts installed, the OS process also stays much smaller. Fonts installed while the BEAM is running are not seen until it restarts. Directories in `:extra_fonts` are still scanned on every compile.
- **Changed:** Typst's layout cache is freed before the PDF or PNG is exported, which lowers peak memory when large documents compile concurrently. On Linux, peak memory for 3,000-item documents fell by about 40% with 4 running at once and 60% with 14. With 14 at once, each compile also used about 45% more CPU time, with throughput about the same.
- **Changed:** converting Elixir data to Typst values makes fewer copies. A template that iterates over a map now sees its keys in the same order on every compile in a running BEAM; before, the order was random. Maps with more than 32 keys are still not sorted.

## 0.10.2

- **Fixed:** Rust dependencies are updated, which picks up security fixes in `serde_json` and `url`.
- **Internal:** ureq 3.6 switched its default TLS crypto library from `ring` to `aws-lc-rs`. Imprintor stays on `ring`, which is already known to build for every precompiled target.
- **Internal:** merging a version bump to `main` now builds the NIFs, tags the release and publishes to Hex with [Workload Identity](https://hex.pm/docs/workload-identity), without a stored API key.

## 0.10.1

- **Fixed:** native memory no longer grows while compiles keep overlapping ([#24](https://github.com/mfeckie/imprintor/pull/24)). 0.10.0 cleared Typst's cache only when no compile was running. Now each compile that finishes drops every cache entry that no running compile has used.

## 0.10.0

- **Added:** a `:pdf_tagged` option on `Imprintor.Config.new/3` ([#25](https://github.com/mfeckie/imprintor/pull/25)). PDFs stay tagged for accessibility by default; pass `pdf_tagged: false` to leave the tags out. The PDF/A-1a, A-2a, A-3a and UA-1 standards require tags, so combining `pdf_tagged: false` with one of these returns `{:error, "cannot disable PDF tags because they are required by ..."}`.
- **Fixed:** compiles that use a Typst package (`#import "@preview/..."`) no longer fail with `file not found ... typst.toml` when the package cache is incomplete. Before, a package directory counted as cached if it existed. OS temp cleaners can empty the cache and leave the directories behind, and an interrupted download leaves a partial package. Both caused every later compile to fail until the cache was deleted by hand. A package now counts as cached only when its `typst.toml` is present, otherwise it is downloaded again. Packages are unpacked into a temporary directory and then moved into place, so a partial package never appears in the cache.
- **Internal:** a CI workflow now runs formatting checks and the test suite, with the NIF built from source, on every pull request.

## 0.9.1

- **Fixed:** native memory no longer grows with every compile ([#21](https://github.com/mfeckie/imprintor/pull/21)). Typst stores memoized compile work in a cache that the whole OS process shares, and it is only freed when the host clears it. Imprintor never cleared it, so every `compile_to_pdf`/`compile_to_png` call (and the `_file` variants) left its entries behind for the life of the BEAM. This memory is native, so `:erlang.memory/0` stays flat while the OS process size keeps growing, until the process can be killed for running out of memory.
- **Changed:** Imprintor now clears this cache when the last running compile finishes. While any compile is still running, the cache is left alone, so concurrent compiles don't throw away each other's cached work. Benchmarks of compiles run one after another showed no change in compile time.
- **Note:** clearing the cache keeps its allocated memory for reuse. The OS process size settles near the peak reached by the largest compile (or the largest set of concurrent compiles) instead of dropping back, but it no longer grows with the number of compiles.

## 0.9.0

- **Changed:** precompiled NIFs are no longer built for NIF version 2.15 (OTP 22/23). This has no effect on users because imprintor requires Elixir 1.17+ (OTP 25+), which uses NIF 2.16+.
- **Fixed:** `rustler_precompiled` is updated to 0.10.1 (now required, `~> 0.10`), which fixes NIF downloads from GitHub releases that failed with `{:header_too_long, {:max, 10240}}`. Rust dependency lockfile updates are included.
- **Added:** precompiled NIFs are now built for NIF version 2.18 (Erlang/OTP 29).
- **Changed:** the `x86_64-apple-darwin` NIF is now cross-compiled on an Apple Silicon (`macos-15`) runner instead of `macos-15-intel`, because GitHub is retiring the Intel macOS runner images.

## 0.8.0

- **Added:** precompiled NIFs for Intel Macs (`x86_64-apple-darwin`, built on the `macos-15-intel` runner). `arm-unknown-linux-gnueabihf` is now in `targets:`; it was already built and published, but could never be downloaded.
- **Fixed:** `config :rustler_precompiled, :force_build, imprintor: true` is now honoured. Imprintor always passed `force_build:` to RustlerPrecompiled, which overrode that config, so only `FORCE_COMPILE=1` could force a source build.
- **Docs:** the README lists the precompiled targets and explains how to build from source: Rust 1.92+, adding `:rustler`, and using `mix compile` rather than `mix deps.compile imprintor`. Its examples now use `sys.inputs.elixir_data` (a bare `elixir_data` fails with `unknown variable: elixir_data`).

## 0.7.0

- **Added:** `Imprintor.compile_to_png/1` and `Imprintor.compile_to_png_file/2` — render a Typst template to PNG image(s) instead of a PDF ([#16](https://github.com/mfeckie/imprintor/issues/16)). Multi-page documents produce one binary/file per page; `Imprintor.Config` gains an optional `:ppi` field (defaults to `144.0`, matching `typst-cli`).
- Bumps typst/typst-kit/typst-pdf to 0.15.1 and rustler to 0.38.0.
  - **Note:** generated PDFs are now minified by default (Typst 0.15 changed this default), so output bytes will differ from previous versions even though content is unchanged.
  - **Note:** generated PDFs are now tagged for accessibility by default (Typst 0.15 always writes a baseline-tagged PDF, even without requesting the `ua-1` standard).
  - **Note:** if you reference a variable font by a name like `"Inter Variable"` via `:extra_fonts`, Typst 0.15 now trims `Variable`/`Var`/`VF` suffixes from font family names — use the base family name (e.g. `"Inter"`) instead.
  - **Note:** if your Typst templates use backslashes in `#import`/`#include`/`image()` paths (e.g. on Windows), Typst 0.15 no longer allows backslashes in these paths — use forward slashes.

### 0.1.0

- Initial release
- Basic Typst template compilation using native Rust
- PDF generation with data access using `elixir_data` variable  
- Support for nested data structures and array iteration
- Configuration-based API with `Imprintor.Config`
- Custom fonts support
- Comprehensive test suite

## 0.3.0

Breaking Change - All externally supplied data is now to be accessed via `sys.inputs.elixir_data`, this is to make things more in keeping with how the CLI for Typst works.

If you were previously accessing `elixir_data` global, just change to `sys.inputs.elixir_data`


## 0.4.0

- **Added:** `Imprintor.compile_to_pdf_file/2` — convenience function to compile a Typst template and write the resulting PDF directly to disk (returns `{:ok, path}` or `{:error, reason}`).

## 0.5.0

- Adds windows as a precompiled target [via](https://github.com/mfeckie/imprintor/pull/11)
- Bumps typst to 0.14.2
- Updates dependencies