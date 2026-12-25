# Architecture

kanade.rs separates receiver ownership, signal processing and presentation.
The [GraphQL schema](../../graphql/schema.graphql) defines controls and status; binary I/Q travels separately through the versioned [wire protocol](../../crates/protocol/src/lib.rs).
The same [portable Rust DSP](../../crates/dsp/src/lib.rs) serves browser playback and native audio recording.
See the [architecture decision records](../adr/README.md) for technical rationale.

## Process roles

| Command | Receiver owner | UI and recording |
| --- | --- | --- |
| `kanade serve` | Native device actors | Control/subscription/I/Q service and recording; no Web assets |
| `kanade ui --loopback` | Native device actors in the same process | Embedded UI and local recording |
| `kanade ui --connect HOST:PORT` | The upstream server | Embedded UI and streaming relay; recording stays upstream |
| `kanade ui --standalone` | The browser's WebUSB controller | Static assets only; recording and scheduling are unavailable |

A UI command requires exactly one source flag.
Native UI hosting binds to loopback; exposing a source interface requires an explicit `serve --bind IP`.
The relay forwards session identities, generations, acknowledgements and bounded I/Q frames without another sample pool or DSP stage.
Transport has no authentication or encryption, so remote sources belong on a trusted network or protected tunnel.
UI endpoints enforce loopback Host/Origin admission; source endpoints accept native clients and reject browser Origins.

## Shared receiver ownership

One actor serializes USB operations for each device and exclusively owns its native USB handle.
Sessions register their selected frequency and channel bandwidth, with independent start/stop controls and demodulation.
The first attached session controls shared gain, PPM and explicit RF settings; that role transfers deterministically when it leaves.
A channel or centering request can move the shared RF center only while retaining every reserved channel.
Incompatible requests fail without changing the current capture or accepted settings.

Capture uses 75% of a known source maximum, otherwise the 2.048 MS/s fallback.
The native RTL adapter reports a 3.2 MS/s driver limit, yielding 2.4 MS/s; this is a backend contract, not a measurement of each physical receiver.
Channel allocation uses the usable 88% of capture width and includes channel bandwidth at both edges.
GraphQL subscriptions publish current RF settings, session-specific tuning limits, controller status and inventory changes.
Session revisions prevent late responses from overwriting newer state.

Acquisition stops after the final active listener stops.
The device is released after the final attached session disconnects.
Active recordings hold their own sessions, and closing a relay connection removes only its own sessions.
A failed start or stop closes the browser's partially opened resources so socket cleanup can release ownership.
A source transport failure ends the session; the next Listen opens a new one.

## Receiver lifecycle

| State | Operation and result |
| --- | --- |
| Disconnected or Error | Connect enters Connecting, attaches the device and reaches Ready |
| Ready | Start reaches Receiving; configure applies shared RF settings; disconnect releases the attachment |
| Receiving | Stop passes through Stopping to Ready; RF changes pass through Configuring and resume reception |
| Any attached state | Hardware failure reaches Error and releases USB; socket closure disconnects that member |
| Connecting, Configuring or Stopping | The actor completes the current operation before processing another command |

Each accepted transition records identity, previous/new state, UTC timestamp and reason.
Each native session records its initial state and retains the latest 128 entries in memory.
Rejected requests and no-ops do not append successful transitions.
Hardware configuration failures release ownership because the actual applied configuration is uncertain.
Transient receiver sessions have no database or durable Header–Detail records.

## I/Q delivery and generation isolation

Raw samples are interleaved unsigned eight-bit I,Q pairs with a little-endian protocol header.
Every applied RF configuration advances a generation; stale generations and discontinuities reset downstream DSP, PCM and visual state.
Worker acknowledgements follow processing rather than socket receipt.
Bounded acquisition and unacknowledged-delivery queues discard oldest unsent data under pressure and report application drops.
RTL2832U has no hardware sample counter, so these diagnostics cannot establish loss inside the device.

A sample-duration pool decouples USB read completions from browser delivery:

| Pool state | Behavior |
| --- | --- |
| Stopped | Start or resumed configuration clears old data and enters Buffering |
| Buffering | Accumulate at least 200 ms at the applied sample rate, then enter Flowing |
| Flowing | Deliver paced chunks of at most 16 ms; underflow returns to Buffering |
| Any state | Stop, source failure or generation change clears the old pool |

The bounded capacity includes the target, the largest observed USB read and a delivery chunk.
Acquisition continues while clients are slow; overflow drops complete chunks and marks the next frame discontinuous.
Pool transitions are ordered and logged within the current process.
The pool adds at least 200 ms at startup and after underflow, with additional latency from USB completions and audio output buffering.
Native recorders tap I/Q before this pool and before browser acknowledgements.

## Browser processing and presentation

A dedicated Worker runs Rust/Wasm demodulation, filtering, noise reduction and FFT analysis.
An AudioWorklet consumes stereo PCM through bounded shared-memory transport.
The listening session requests a screen wake lock while the document is visible and the receiver is receiving.
The browser owns this temporary lock, and the UI releases pending grants when listening ends or the document is hidden.
Recording alone leaves the screen sleep policy to the device.
Configuration and generation changes clear stale processing/output state; browser settings become current only after application succeeds.
[DSP design](dsp.md) describes mode-specific filters, Audio mode and optional pilot/sideband observations.
Mono output selection does not stop observations used by noise reduction.
The [NR pipeline](nr-pipeline.md) validates domain/rate/data dependencies between independent method crates and keeps original I/Q available to stages.
The [method sources](../ip/README.md) identify implemented NR methods and their cited publications.

The worklet measures L/R RMS and peaks before playback volume.
Peaks hold for 500 ms and fall at 18 dB/s using consumed-audio time.
Meter geometry spans -60 to +3 dBFS, with visible ticks through 0 dBFS.
The spectrum FFT, waterfall, levels and signal display target 15 fps below a viewport width of 40 rem and 60 fps at wider sizes.
Viewport changes update the display clocks without resetting the receiver or PCM buffer.
A bounded visual queue presents distinct FFT windows and drops old images if rendering falls behind.
Canvas resize redraws FFT data and bounded waterfall history at the new resolution.
An intentional Stop retains the last plots; a new session or unexpected loss clears them.

Shared dropdowns use the browser popover top layer so dialog scrolling and footers cannot clip their options.
Positioning follows the trigger on scrolling/resizing and opens upward when the viewport requires it.
The native dialog retains focus and dismissal ownership.

Zustand stores browser-local receiver, source, volume, device and view preferences.
Hydration precedes default device selection; reload restores settings without starting reception.
Invalid settings fall back to defaults, and unavailable browser storage produces an observable warning.
Session identities, ownership, playback, diagnostics, plots and modal state remain transient.

Every UI mode shares a root-scoped Service Worker that verifies and caches the complete static export, including Wasm and audio workers.
Updates wait for existing controlled tabs and installed-app windows to close; no forced takeover interrupts reception.
Runtime configuration is network-first with a three-second timeout and validated per-origin fallback, while receiver APIs, streams, mutations and downloads remain network-only.
Cached HTML preserves isolation headers, and native PC hard reload retains its one-navigation bypass.
See the [offline guide](../guides/offline.md) and [decision](../adr/0010-offline-ui-and-deferred-updates.md) for installation, update and recovery limits.

## Browser-owned standalone reception

Standalone serves the static export and isolation headers without native receiver APIs or recording storage.
A runtime manifest selects WebUSB; server-backed routers select the native/relay transport explicitly.
The WebUSB driver handles device registers and raw bytes only; Rust/Wasm still owns DSP.
Secure-context capability checks guard access, and a user gesture opens the USB chooser.
Authorized-device and physical USB events update discovery.

The tab's USB controller serializes control operations and retains the latest 32 receiver transitions in memory.
Two bulk reads remain queued on the same USB connection to overlap transfer completion latency, while delivery preserves request order.
Stop and retuning drain both old-generation reads before changing RF settings or starting a new generation; a failed transfer releases the source.
Stop, failure and cleanup cancel reads and release the interface.
Retuning resets buffered I/Q and advances generation before delivery resumes.
The browser uses its own bounded 200 ms pool with explicit underflow/overflow handling.
Server-only recording controls remain visible but disabled and do not create API requests or subscriptions.

## Durable recording and calendar reservations

The recording owner uses SQLite through SeaORM, with official ordered named migrations.
The initial migration uses frozen entity models; subsequent schema changes add new migrations.
Pending migrations run transactionally, and an OS lock prevents two schedulers from sharing one state directory.

A Schedule is a JSCalendar template with Enabled, NeedsAttention and Deleted states.
The stored IANA server time zone and `jscalendar-kit` Event determine recurrence.
Registration, date edits and daily checks validate a rolling two-year horizon and connected reservation overlaps.
A schedule's name, device, reception parameters and encoding form an immutable bundle; only calendar fields can change, guarded by a revision.
Rejected edits change neither revision nor successful history.

A RecordingRun is the Header with zero or more Output Details.
Preparing can have no files; each Output has its own ID, a Run foreign key and a unique per-Run part number.
Executed runs retain schedule/device/settings snapshots after later edits or deletion.
Run states are Preparing → Recording → Finalizing → Completed, with guarded Failed, Cancelled and Interrupted exits.
Outputs follow Writing → Ready/Incomplete → Deleting → Deleted.
Current state and append-only transition history commit together, including transition UUID, owner, previous/next state, UTC time, reason and ordering key.
Initial history has no prior state; rejected transitions and retried no-ops do not append successful transitions.

Active recordings lock RF settings for their compatible reservation component.
Gain, tuner AGC and PPM must agree; compatible listeners continue while incompatible listeners retain their intent in a suspended state.
Scheduled recording can end an incompatible manual run at its published deadline.
Releasing the lock recalculates listening coverage without undoing an explicit Stop.
Each recording has its own bounded queue.
Overflow or a changed capture generation fails the recording and reports the cause.

Audio outputs encode 48 kHz stereo PCM as WAV, FLAC or MP3 through the shared portable DSP.
I/Q outputs bypass DSP and preserve original complex samples in an uncompressed SigMF archive with applied RF rate/center and reception metadata.
Output duration uses its immutable sample rate; frames mean PCM frames or complex I/Q samples according to format.
The recorder rotates bounded output segments without creating an empty trailing part.
Temporary files become Ready only after finalization and publication; failures preserve valid finalized prefixes with their reason.
Deletion first commits Deleting, then unlinks, and can resume after restart.
Graceful shutdown finalizes available data; restart interrupts unfinished work without resuming an elapsed occurrence.

## Recording controls and contracts

Listen and Rec are independent; either can stop while the other continues.
Tab-scoped manual request identities select which runs the reception Stop recording button owns.
The global activity dialog lists all active runs and can stop each independently, including schedules; stopping a scheduled run preserves future reservations.
Subscription state determines current activity rather than late HTTP acknowledgements.
The first subscription snapshot initializes the last failure ID.
Later snapshots raise a failure alert only when the ID changes and the failure includes an error.
These UI claims are selection state, not API authorization.

New schedule snapshots committed reception settings when its form opens.
Existing schedule edits show calendar controls without exposing editable reception bundles.
Schedules and Recordings have independent flat 50-row pages; ended schedules are filtered without deleting their records/history.
Next start and expiration are read projections of the same recurrence plan used by execution.
Dates use browser-language formatting in the recording owner's time zone.

GraphQL defines typed recording/schedule inputs and the RecordingFormat enum WAV/FLAC/MP3/IQ.
Chigiri binds the wire enum to the Rust domain enum; GraphQL Code Generator derives TypeScript types and the operation SDK from the same SDL.
Both generators retain source-bound ownership and isolated reproduction.
ID-addressed download endpoints stream finalized outputs with Range support, including through a relay.
[Recording](../guides/recording.md) documents paths, formats, recurrence rules and recovery behavior.
