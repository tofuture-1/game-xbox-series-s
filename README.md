# Series S PC Runtime

A Windows x86_64 runtime that runs a **Series S console title** on a PC: the
title's own code, shaders and data are supplied by the user; this repository
contains only the compatibility layer.

- **License:** GPL-3.0 (see [LICENSE](LICENSE)).
- **Language/toolchain:** Rust 1.98.1, MSVC build tools with a Windows SDK.
- **No game files** are included or required in the repository: point it at a
  title you own at runtime.

## What it does

- Loads the console image and provides the kernel, filesystem, input, audio and
  memory services it expects.
- Translates the console's GPU programs to host shader programs (about 26,600
  containers), with fallbacks for descriptor reads used as data and for wave64
  compute programs, and a whitelist so the wave-wide form is used only by the
  compute programs that need it.
- Presents through a host swap chain with a two-plane composite for the
  console's display path, and keeps the title's CPU-visible memory in step with
  what its GPU programs write.
- Input is keyboard and mouse, mapped onto the console pad (separate on-foot and
  in-vehicle layouts, rebindable from a TOML file).

## Running

```powershell
# Build (from this checkout)
cargo build --release

# Run the runner against a title you own (the runner is the exe cargo just built)
$runner = Get-ChildItem target\release\*.exe | Where-Object { $_.Name -notmatch 'deps' } | Select-Object -First 1
& $runner.FullName run <path-to-title.exe> --console series-s --execute
```

Environment variables set the title directory, cache and data directories, and
the memory, rendering and input tuning knobs; they are documented in
`docs/`.

## Measured on the reference machine (RTX 4070 Laptop, 8 GB)

- world segments: **7.7–8.1 fps median** (frame p50 123–130 ms), p99 163–428 ms
- **620 s runs with no device removals** and no unhandled exceptions
- 2 of the 26,599 shader containers still untranslated
- private memory peak 20.0 GB, card memory peak 6.1 GB

Limits: the title's own GPU work is 55–76 ms a frame, so 30 fps is not reachable
on this class of hardware; 8 GB of card memory leaves part of the title's asset
stream queued, which shows up as lower-detail models in some cutscenes.

## Diagnostics kept inside the process

- frame interval percentiles and memory/card peaks (no external sampling)
- native-frame capture and a metrics script for objective rendering checks
- an input trace that logs the pad line handed to the title
- pipeline and descriptor counts per second

## Attribution

Derived from the GPL-3.0 **cool_fox** codebase (f4b48ad, pareto-residency),
itself a fork of the earlier compatibility-layer project. Modifications in this
repository are those listed above; see the commit history for details.
