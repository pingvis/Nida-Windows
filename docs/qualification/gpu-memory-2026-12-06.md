# GPU memory after a size change, and at the VRAM limit: 6 December 2026

Classification: **experimental**. The causes below are confirmed by a
regression test on a software Vulkan device (lavapipe). Nothing here has been
run on the operator's RTX 3060 Ti or on a 4–6 GB laptop yet; see "Not yet
verified".

Source: findings 1 and 2 of the live soak of the installed 0.9.9
(`docs/qualification/soak-2026-12-06-installed-099.md`, on branch
`claude/project-thread-9h5il0`).

## Finding 1: no recovery after 1080p → 4K → 1080p

### Cause (confirmed)

wgpu's default memory hints (`MemoryHints::Performance`) sub-allocate GPU
memory from shared 128–256 MB heaps (gpu-allocator, on both DX12 and Vulkan).
A heap is given back only once every allocation in it is freed.

- At 4K each full-frame colour target (3840×2160 Rgba16Float) is 66 MB, so a
  256 MB heap holds three of them with room for about three 1080p targets
  (16.6 MB) beside them.
- On the way back to 1080p every new 1080p target is created while the 4K one
  it replaces is still alive (`self.texture = create(...)` allocates before the
  old value drops, and wgpu frees only once the GPU has finished with it). The
  new targets land in the room beside the 4K ones.
- When the 4K targets are freed, every 4K-era heap still holds a few 1080p
  targets, so none is given back. The show keeps its 4K-era reservation at
  1080p. On the 8 GB card that was spilled into system memory (6.7 GB shared),
  and every frame read part of its pictures over PCIe: 15–25 fps.
- Removing the inputs freed the heaps, which is why re-adding them fixed it.

Not the cause: the targets were resized correctly (`Mixer::resize`,
`Channel::resize`, `Deck::resize` all recreate at the new size), and no
`resolution_changed` consumer holds old textures.

Regression `internal::mixer::tests::gpu_memory_reserved_returns_after_a_size_excursion`
(12 inputs at 1080p, to 4K and back, allocator report after each), lavapipe:

| Build | Fresh 1080p | At 4K | Back at 1080p | Result |
| --- | --- | --- | --- | --- |
| Before (`MemoryHints::Performance`, two targets per input and layer) | 448 MB | 2112 MB | **2112 MB** | fails |
| After | 415 MB | 1649 MB | **415 MB** | passes |

### Fix

`renderer::context::memory_hints()` caps sub-allocated blocks at 16 MB
(`SUBALLOCATED_BLOCK_MAX`). Every full-frame target from 1080p Rgba16Float up
is then its own allocation, freed with its texture; small textures and
buffers still share heaps. This is the usual practice for large render
targets on D3D12.

### The 100 ms "gpu wait"

`gpu wait` was pinned at about 100 ms because the engine thread stops waiting
for a frame's GPU work after `GPU_PATIENCE` (100 ms,
`usecases/ui/runner/engine_thread.rs`). It is the cap on the wait, not the
GPU's time: the frames were taking longer than that on the GPU. Unchanged.

## Finding 2: no graceful degradation at the VRAM limit

### What used the memory

Every input held four full-frame targets: its channel's composite and effect
ping-pong target, and its layer's texture and second texture. At 4K that is
265 MB an input, about 8 GB for 30 inputs, before video, effects, outputs or
the recorder. An input with one layer and no effects never touches the two
second targets.

### Changes

1. **Second targets only when used.** A layer's second texture
   (`Deck::fit_texture_b`) has the layer's size only while the layer has
   effects; a channel's ping-pong target (`Channel::fit_effect_ping`) only
   while the channel has effects or more than one layer. Otherwise each is a
   single texel. This halves what a plain input costs: 30 plain inputs at 4K
   go from about 8 GB to about 4 GB.
2. **Budget watch.** The system monitor thread reads the OS's budget for
   Nida's dedicated GPU memory and its use (DXGI `QueryVideoMemoryInfo`, once a
   second, off the render thread). At 95 % of the budget:
   - every off-air tile is held (`Mixer::hold_tiles`): its last picture
     stays, its channel is not drawn, so its pictures are not touched and the
     OS can keep them in system memory without costing Program frames.
     Cued, tapped and on-air channels are still drawn every frame;
   - the operator gets one warning: "GPU memory full (x of y GB). Input
     previews paused to keep Program smooth. Lower the resolution or remove
     inputs you do not need."
   Previews resume below 85 %, after at least 10 s, with an info notice.
3. **Size check.** Choosing a render size logs the full-frame targets the
   show needs at it, and warns when they alone exceed 80 % of the budget.
4. **Evidence.** The allocator's in-use and reserved bytes are logged
   (`[GPU MEMORY]` in `nida.log`) before a size change and 3 s after it, and
   when memory runs short. `/api/state` pacing gains `tiles_held`,
   `gpu_memory_budget`, `gpu_memory_used` and `full_frame_targets`.

Effects and transitions are still compiled on first use. Nothing is preloaded.

## Tests

Run serially (`--test-threads=1`) on lavapipe (Mesa 25.2.8):

- `internal::mixer::tests::gpu_memory_reserved_returns_after_a_size_excursion`
  (finding 1, fails before the fix as shown above)
- `internal::mixer::tests::an_input_holds_second_targets_only_while_it_has_effects`
- `internal::mixer::tests::a_channel_of_two_layers_holds_its_second_target`
- `internal::mixer::tests::held_tiles_are_not_drawn_but_a_cued_channel_is`
- `app::gpu_memory::tests::*` (hold and release thresholds)

## Not yet verified

- The soak's sequence on the RTX 3060 Ti: 30 inputs, 1080p → 4K → 1080p,
  then fps, shared GPU memory and the `[GPU MEMORY]` log lines. Expected: 60
  fps and shared memory back near 0.9 GB within a few seconds of the change.
- 4K with 30 inputs on the 8 GB card and on a 4–6 GB laptop: whether holding
  tiles keeps Program at rate once the budget is reached, and how long WDDM
  takes to demote the untouched pictures.
- The DXGI budget read (Windows only) has only been compile-checked by CI.
- Allocation cost: full-frame targets now each get their own heap. Creating
  ~60 of them on a size change should cost a few milliseconds more, not
  seconds; the first 4K frame (1725 ms in the soak) should be measured again.
- Not covered: deck previews in the control window still read their layer's
  full-size texture while their tile is on screen; the right-hand panel is
  being changed in another thread, so it is left alone here.
