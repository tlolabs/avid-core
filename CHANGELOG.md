# Changelog

## 0.4.7 - 2026-12-13

- Update linked media builds to signed FFmpeg 9.1, zlib 1.4 and x265 4.4.
  Pin CMake 4.5.1 for x265 and keep the historical executable runtime intact.
- Update Rust to 1.100.1 and raise the minimum supported version to 1.88
  for SHA-2, OxiPNG and Zopfli. Refresh the lockfile, image codecs, license
  records and Windows bindings.
- Refresh FluidAudio, MLX Audio, MLX Swift and SwiftPM dependencies. Keep the
  patched portable Whisper SDK on 1.8.2 pending a compatible safety patch.
- Include Apple file-access privacy manifests and exclude managed iOS model
  caches from backups. Launch the iOS integration host with UIKit scenes and
  document host requirements for App Store distribution.
- Check the actual onset of decoded tones, including FFmpeg 9.1’s zero-based
  Vorbis timestamps. Preserve regression coverage for delayed tracks.
- Update the Android integration example and weekly smoke tool pins. The
  Sunday schedule and four Linux and Windows targets are unchanged.

## 0.4.6

- Select the installed native Clang for FFmpeg's build-time tool checks on the
  Windows x64 and ARM64 runners.
- Configure x264 with Bash and link the static x265 math-library dependency on
  Linux and Android. Retain diagnostic output from failed FFmpeg configure checks.

## 0.4.5

- Document the Codex, Gemini and Copilot audit loop for requested reviews.
- Match Rust and Swift caption behavior for mixed-case and Apple locale
  identifiers, require timing consistently for visible words, and flatten bare
  carriage returns in exports.
- Harden model imports, receipts and locks, including guarded Unix opens and
  durable receipt writes before installation.
- Align the smoke-policy test and examples with the Sunday CI schedule.

## 0.4.4

- Recognize Apple locale identifiers with underscores when joining captions in
  languages that normally omit spaces.
- Add regression coverage for locale handling, caption formatting and timestamp
  validation.

## 0.4.3

- Verify model bytes while copying imports, retaining independent staged-file
  verification before publication and using a size-bounded transfer buffer.
- Reduce repeated caption text allocation and scan work, preserve caption markup
  escaping and line formatting, and validate transcripts before applying offsets.
- Ignore untimed whitespace tokens in empty Swift caption segments.
- Update locked dependencies and the Rust toolchain while preserving the Rust
  1.85 floor with the existing SHA-2 0.11.0 pin.

## 0.4.2 - 2026-11-19

- Protect installed Rust transcription models from receipt filename collisions
  and verify the receipt when reimporting a model.
- Validate the Swift model subdirectory before installing or importing a model
  into the cache.
- Reject caption timestamp overflow and reduce word copying during cue generation.
- Isolate concurrent archive downloads and extract linked SDK sources in one
  validated pass. Failed extraction leaves the destination available for retry.

## 0.4.1 - 2026-11-16

- Recheck cancellation and protected paths after output flushing and before
  publication retries; observe cancellation from the final decoded-audio callback.
- Preserve the requested artwork clock for Simple timelines so later clips'
  audio stays synchronized at frame rates other than 25 fps.
- Release each Simple timeline source after its first frame, retaining the
  composed frame cache without accumulating full-resolution decoder buffers.
- Prepare Simple artwork sequentially to avoid source-sized scaling scratch per
  timeline branch. Reject timeline durations that round to an unbounded zero
  FFmpeg trim with a structured unsupported-capability error.
- Validate Apple binary deployment minima, desktop compiler OS/ABI and complete
  Windows runtime dependencies; reject source omissions in linked build receipts.
- Extend ABI lifecycle/reentrancy coverage and the Android host's independent
  decoded-media checks. Add explicit decoded comparisons with the historical
  renderer and a platform-specific ATIV/EnCAP migration handoff.
- Remove a redundant timeline path clone and validation pass while retaining
  validation of original inputs and protection of the final output path.

## 0.4.0 - 2026-11-16

- Production media uses directly linked FFmpeg libraries; constructor changes to `Renderer::new()` and explicit historical `LegacyRenderer` requires `legacy-subprocess`.
- Added versioned C ABI and thin C/Swift/JNI hosts, linked artifact profiles, portable transcription/model contracts and an optional pinned whisper.cpp recognition adapter.
- Preserved existing settings/state and immutable executable runtime contracts. Native qualification and provider/forced-alignment coverage remain explicitly incomplete; see `docs/linked-status.md`.
- Release the complete source workspace, including the local bridge crates. This is a source-library release; compiled linked candidates remain unqualified and are not release assets.

All notable changes to AVID Core are recorded here. Versions follow [Semantic Versioning](https://semver.org/). Earlier details remain in Git history and GitHub Releases.

## 0.3.3 - 2026-11-10

### Changed

- Borrow probe-cache lookup paths and retain only the latest fingerprint/value
  per path, preserving full identity checks and the 1,024-path bound.
- Deduplicate exact source-path spellings within each protection call while
  keeping publication checks fresh.
- Validate PNG opacity through transformed rows, including Adam7 passes, without
  allocating an extra decoded frame. Preserve strict checksums, error precedence,
  sample depth, metadata policy and compression defaults.
- Retain bounded process-output tails with a deque to avoid repeated buffer
  shifts, preserving capture limits, progress parsing and child cleanup.

### Fixed

- Separate cold and warm benchmark measurements, use the selected tool pair
  consistently, and report sample counts and startup overhead explicitly.

### Verification

- Add cache identity/capacity, alias freshness, PNG corruption/Adam7 and capture
  regression coverage. The [performance audit](docs/performance-audit-2026-11-10.md)
  records measured phase/resource benefits, controlled media comparisons and
  limitations; no general export or whole-PNG speedup is claimed.
- Public APIs, persisted settings, media behavior, runtime authentication and
  the immutable FFmpeg provider contract remain unchanged.

## 0.3.2 - 2026-11-08

### Added

- Source-built, exactly pinned JPEG/PNG optimization with lossless defaults, ImageOptim-style serializable settings for both hosts, metadata controls, opaque album-artwork validation and safe staged output.
- Separate Apple transcription packages with verified upstream model downloads,
  WhisperKit, Parakeet and MLX adapters, word timings, and caption export.

### Changed

- Exclude local audit evidence from source packages.
- Pin local builds and weekly native smoke compilation to Rust 1.99.1.

### Fixed

- Normalize composed artwork to square pixels using verified FFmpeg capabilities,
  fixing portrait timeline concatenation across different source aspect ratios.
- Select GIF/APNG demuxer options by content, preserve PerFrame animation timing,
  and keep Simple exports static; avoid APNG seek-loop decoder hangs and hold the
  last frame after finite APNG playback.

- Reject source/protected destination aliases through missing directories, `..`
  and symlinks, and repeat image output protection after creating the stage.
- Reject malformed PNG palette/transparency data before opacity verification.
- Reject corrupt PNG ancillary checksums before metadata stripping can discard them.
- Strip JPEG trailers and avoid injecting JFIF metadata into EXIF-only images.
- Parse padded FFmpeg progress values and reset fields between progress blocks.
- Invalidate Unix probe caches after same-size replacements with preserved
  timestamps; bypass the cache on platforms without reliable replacement identity.
- Join both tool-validation workers before returning errors and return worker
  startup failures as errors.

## 0.3.1 - 2026-10-20

### Changed

- Declare AVID Core-owned source GPL-3.0-or-later, with the EnCAP-derived rights basis documented in the licensing review.
- Establish source-library documentation, dependency inventory and release policy.
- Bound timeline artwork probing to four workers per render and translate worker panics and thread-start failures into errors.
- Close staged output handles before atomic publication and retry transient Windows sharing and lock errors.
- Pass platform publisher inputs through quoted environment variables rather than interpolating them into shell source.
- Exclude release tooling and generated runtime release plans from the published crate package.

## 0.3.0

### Changed

- Refactor the shared media engine into a host-supplied runtime source library for ATIV and EnCAP.
