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

Known devices retain their formats so a background probe cannot reopen a camera
that another input starts using during the scan. Device IDs remain assigned by
unique ID, and applying a listing does not replace active captures. A failed
enumeration retains the previous listing. Native Blackmagic discovery is merged
again when results arrive so its newer device arrivals are preserved.

The initial scan still runs during camera-manager construction, before playback.
`--no-camera` never starts a discovery worker. Shutdown drops the result receiver
without waiting for a driver stuck in enumeration; the worker owns only its
device metadata, not the manager or GPU context.

Regression coverage in `src/internal/camera/discovery.rs` checks polling while a
driver is blocked, coalescing repeated requests, retry after worker failure,
and dropping the manager while a driver remains blocked.
