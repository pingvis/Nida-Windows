# Camera reconnect scans during playback

A disconnected camera input used to enumerate cameras and probe their formats
on the show thread every two seconds. On the affected Windows machine a manual
scan took 885 ms, matching the repeated 0.8–1.4 second mixer stalls. An isolated
64×64 show also stalled during the same synchronous reconnect scans.

Reconnect scans and the manual camera refresh now run in a background worker.
Only one scan may be outstanding; the render loop polls its result without
waiting, and consumes completed manual scans even if no input is disconnected.
Newly discovered cameras can be bound on the next frame instead of waiting for
the next two-second retry.

Cameras capturing or starting retain their formats, because reading formats
opens the device. Idle cameras are read again on each scan, so a device whose
modes change while plugged in (an ATEM switched to another video standard) is
not left with a stale list. If a camera starts while the worker reads it, or
its formats cannot be read this time, the listing keeps the formats it had. Device IDs remain assigned by
unique ID, and applying a listing does not replace active captures. A failed
enumeration retains the previous listing. Native Blackmagic discovery is merged
again when results arrive so its newer device arrivals are preserved.

The initial scan still runs during camera-manager construction, before playback.
`--no-camera` never starts a discovery worker. Shutdown drops the result receiver
without waiting for a driver stuck in enumeration; the worker owns only its
device metadata, not the manager or GPU context.

A scan outstanding for 15 seconds counts as stuck in the driver. The operator is
told once, and a replacement worker may start. After two workers have been
abandoned, a third that also hangs is kept rather than replaced (each holds a
thread), and the operator is told that cameras will not be found until restart.
A late result from that worker is still applied.

Regression coverage in `src/internal/camera/discovery.rs` checks polling while a
driver is blocked, coalescing repeated requests, retry after worker failure,
dropping the manager while a driver remains blocked, and the bounded replacement
of stuck workers. `src/internal/camera/mod.rs` covers the operator warning and
format reconciliation.
