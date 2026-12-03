# Windows camera frame rates

Vendored from nokhwa-bindings-windows 0.4.5 (Apache-2.0).
The upstream Media Foundation backend discards every rate whose denominator is
not 1, and reads the denominator as the current FPS. This prevents devices with
rational rates (including 30000/1001 and 60000/1001) from opening.

Decode and round the packed ratio consistently for enumeration, selection and
current-format reporting. Selection retains the original IMFMediaType, preserving
the exact native frame rate. Invalid or zero ratios are ignored.
