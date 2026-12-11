# Upstream overlap inventory

First pass against verified remote refs. The Windows baseline is
`010739efe7299a670dcfedcf00b2e0fe4347fb4f`. The upstream baseline and merge
base are both `2cbf8185c5faf0476b25ceed16c7dfc3b764a839`. Merge `2008918`
already imported that upstream revision. The branch listing exposed only
upstream `main`, and the fork/upstream commit counts were 199/0. Windows
`main` also contains `2c388ed` and `e45c5e1` through fork merge `39339e6`.
These checks establish source ancestry. Installed and released artifacts
have their own revision and qualification records.

| Area | Evidence at the pinned revisions | Disposition and retirement check |
| --- | --- | --- |
| Shared playback and upstream #6 | Upstream `2cbf818` includes draw-driven playback, lookahead and loop changes. Fork `2c388ed` adds fallback deadline accounting in `src/internal/video/cadence.rs`. | Upstream leads on scheduling policy. Retain the current fallback adjustment until a replacement passes draw/timer, seek, loop, pause and Windows distinct-frame checks. |
| Windows decode portion of #6 | Fork `0ce0cf0`, `b2f418c`, `c19e528` add GPU residency, readiness and fence waiting. | Fork owns D3D12 delivery and native waits. Retire a mechanism when its replacement preserves ownership, generations, GPU residency and pacing under Windows load. |
| Preview delivery and shutdown | Fork `9d5246a` and `e45c5e1` cover retained UI snapshots and independent picture delivery. Earlier shutdown work is covered in the historical PR review. | Shared behavior is a candidate for upstream. Keep the contention, source switch, no-extra-copy and bounded shutdown regressions when adopting a replacement. |
| Camera and DeckLink, including upstream #7 | Fork `640f6a5`, `53cabb7` and `7d3750f` cover native capture, rational ATEM rates and background rediscovery. | Keep device bindings and driver adaptations on Windows. The worker pattern can be shared if useful. Replacement must pass hotplug, blocked scan, reconnect and audio/routing checks. |
| Windows core and supporting ports, including upstream #1/#2/#8 | Fork `1063649` starts the Windows core port. The fork also carries Windows capture, keep-awake, PowerPoint, browser hosting, WASAPI and installer work. | Keep platform backends and dependency fixes. Adopt upstream interfaces as they evolve. Remove individual adapters only once the dependent Windows path is covered by its replacement. |
| Recording and encoding, including upstream #4 | Upstream owns shared recording behavior. The fork has additional take naming/output work and Windows NVENC, including `8f87e2a`. Upstream's supplied reply described intended #4 work. | Compare shared naming, reservation and restart semantics before dropping overlap. Keep Windows encoder support and validate simultaneous outputs, finalization and audio. |
| Background effects, Properties and shader caching, including upstream #3/#5/#10 | Fork `3041758` and `5df57c2` cover background builds and mask atomicity. Upstream's pinned Properties implementation still has `channel_fx_hscroll`. The supplied reply described intended #5/#10 work. | Prefer incoming shared UI/build behavior once pending/error state, cancellation and atomic mask creation are covered. Audit compiler-cache overlap separately before retirement. |
| NDI, playlist and audio, including upstream #11/#12/#15 | Upstream already has shared playlist and NDI changes. Fork still adds `src/internal/ndi/receive.rs` and `receive.wgsl`. Scope for audio and playlist proposals is documented in the historical reviews. | Review each behavior independently. Keep only the adaptations or behaviors upstream lacks and the fork still uses. Compare NDI cadence/colour, autoplay, audio routing and persisted settings before removal. |
| MIDI, analyzer and beat detection, upstream #13/#14/#16 | Upstream still calls `MidiDeviceManager::new` during app initialization. The fork has a Windows MIDI policy (`b8b7a0c`), analyzer capture code and a `TempoRange` analysis path. The supplied reply assigned these proposals low priority for the shows discussed. | Defer upstream refresh of these proposals until there is a use case. Keep Windows MIDI safety distinct from a general startup redesign. Review usage and compatibility before removing fork features or their settings. |
| Build and validation, including upstream #9 | Fork has Windows packaging workflows, FFmpeg 9.1 compatibility (`a004293`, `aee141c`) and a Windows CI scope change (`1386086`). | Fork owns Windows build and qualification. Reuse upstream test coverage where portable. Remove SDK shims when dependency versions pass a clean Windows build and package smoke test. |

This is a subsystem-level first pass. The [historical PR review](upstream-pr-review-2026-11-01-v097.md)
and [adoption audit](upstream-pr-adoption-audit-2026-11-01.md) preserve earlier
proposal findings. PR numbers above refer to `kristijonasatpro/Nida` unless
identified as a fork merge. The supplied upstream reply provides scope and
intent. Record a current proposal status and an implementing commit or release
when taking action on an individual PR.

## November intake

The upstream tip at the time was already imported, so step 2 selected
`2cbf818` as the comparison base. Step 3 had no incoming commits at this pin.
When upstream publishes a newer revision, verify its branch and common
ancestor, then start with the playback and preview interfaces in this register.
Use Windows main as the integration branch's starting point and compare only
the incoming change for that batch. The remaining Windows qualification work
is tracked in the [qualification contract](live-production-qualification.md).

## December intake

The [December 9 integration record](windows-upstream-2026-12-09.md) pins
upstream `39123db`, Windows main `5695c54`, and the retained Windows
behaviors. It records the candidate's Windows results and promotion gates.
