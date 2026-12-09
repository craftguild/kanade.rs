# Recording audio

Recording requires `serve`, `ui --loopback` or a `ui --connect` relay to a recording owner.
The standalone Web SDR has no recording backend; its recording and schedule controls are disabled.

Use the segmented navigation to switch between Listen, Schedules and Recordings. Switching views does not stop listening or recording.

## Storage and process roles

`kanade serve` owns recording for every connected UI. `kanade ui --loopback` owns its own recording. `kanade ui --connect HOST:PORT` relays management requests and downloads to the upstream server, without a local recording database or USB handle.

SQLite state defaults to `~/.config/kanade.rs/kanade.sqlite3`. Audio defaults to `~/kanade.rs`. Override both on the recording process:

```sh
kanade --config-dir /srv/kanade/state --recordings-dir /srv/kanade/audio serve --port 8081
kanade ui --connect 127.0.0.1:8081
```

The two path options are global and can appear before or after the command. They are rejected with `ui --connect`; configure the upstream `serve` instead. Help, version, SBOM and license output do not initialize storage. One recording process can use a state directory at a time.

Files use `<frequency-Hz>/<UNIX-seconds>-<output-UUID>.<extension>`. The UI shows recording metadata rather than these names or directories. Audio formats split at 3.5 GiB of source PCM (about 5 hours 26 minutes), keeping container counters within their limits; raw I/Q splits at 3.5 GiB of captured samples. Each segment appears separately in the flat data list. A recording ending exactly at a segment boundary does not create an empty extra segment.

## Manual recording

Press Rec in the Listen view to open format settings, including while listening. Listen and Rec can run together, and either can be started or stopped independently. Receiver settings are captured from the selected device and current listening settings when the dialog opens; the recording dialog does not edit them. Choose WAV, FLAC, MP3 or I/Q (RAW), then Start recording. The last-used format is saved for the next recording. This tab's active manual recording on the selected receiver changes the red button to Stop; pressing it stops those manual runs immediately without a modal. It does not stop schedules or another frontend's recordings. Reloading the same tab retains these manual-request claims.

Like Listen, starting a recording requires the selected receiver to be present in live discovery. An open recording dialog disables Start recording if that receiver disappears; stopping an existing recording remains available.

The red reception button and its white dot stay still during this tab's manual recording. A separate global Rec indicator beside the navigation is gray when idle and red whenever any recording is active. Its red dot stays sharp while only the surrounding shadow breathes; reduced-motion preferences disable this animation. Clicking the active indicator opens a live list of all recordings, including schedules and other frontends, with individual Stop actions. Stopping a scheduled run keeps its future reservations. There is no separate indicator beside the device picker. Stop reception, close the browser or open another UI without stopping the recording; the global list can manage runs whose initiating tab was closed. Browser volume is not applied to recorded audio. The recording process must remain running and the computer must remain awake.

Recording always runs on the recording owner: the upstream server with `--connect`, or the same process with `--loopback`. It receives I/Q before the browser's 200 ms pacing pool, so recording and delayed playback need not align in time. This buffer-related offset is expected; recording is not delayed to synchronize with listening. Recording priority and RF limits still apply when starting or retuning a listener during recording.

Audio is 48 kHz, 16-bit, two-channel PCM for WAV and FLAC; MP3 encodes the same signal. Mono reception produces the corresponding two-channel output. FLAC offers kanade compression effort levels 0–8. MP3 supports CBR and ABR bitrates of 64, 96, 128, 160, 192, 256 or 320 kbps, and VBR quality 0–9, where lower numbers request higher quality. Defaults are WAV, FLAC effort 5, MP3 VBR quality 2 and CBR/ABR 192 kbps.

## Raw I/Q for later analysis

I/Q (RAW) saves the entire source capture as unchanged, interleaved unsigned eight-bit I/Q pairs before software correction, filtering, decimation, demodulation or noise reduction.
The format is independent of the listening demodulator, so recording I/Q keeps the current audio playing.
This uses the recording owner in server/loopback operation, with the same scheduling, RF locks, native queue and failure handling as audio recording.
The static standalone mode retains its existing disabled recording controls.

Each download is an uncompressed [SigMF archive](https://sigmf.org/index.html#sigmf-file-types) with extension `.sigmf` containing `capture.sigmf-data`, `capture.sigmf-meta` and `kanade.json`.
The dataset is `cu8`; the SigMF metadata describes the actual RF center and sample rate, while the kanade manifest retains the selected station, reception settings, capture generation, part offset and sample count.
Capture datetime is estimated from the host's receipt of the first block, with subsequent parts positioned by sample count; it is not a hardware timestamp.
No receiver power calibration or undetectable hardware-loss measurement is implied.

I/Q uses two bytes per complex sample: 2.4 MS/s takes about 4.8 MB/s or 288 MB/minute, and each 3.5 GiB part covers about 13 minutes at that rate.
Stop finalizes the archive metadata without copying the dataset, then makes it available through Recordings.
A capture configuration change or a recording queue failure preserves a finalized valid prefix with its failure reason.
The [development guide](development.md#signal-analysis-tools) shows how to produce NR-off/on audio from the same capture without USB.

## Scheduling

Press New schedule beside Listen and Rec while listening to a confirmed station, or with the desired receiver settings selected. Opening the dialog keeps playback running. Set a name, device, first start, recording length, recurrence and encoding settings. Reception parameters are copied into an independent, read-only bundle; later listening changes do not modify the reservation. Schedules provides date editing and deletion, without a separate creation button. Calendar controls support once, daily, weekly, monthly and yearly rules, including intervals, weekdays, month days and an nth weekday. No end date is the default. Raw calendar documents are not shown.

Required form controls carry a small required badge. Cancel and Save schedule stay in the fixed footer while the form scrolls, and missing required values prevent submission.

Connect the selected receiver when creating a schedule so its capabilities can be checked. A missing receiver is shown as No USB receiver found and prevents creation. Existing schedules can have their dates edited while the receiver is disconnected; this does not reopen USB or update the stored device name. Start times trigger receiver preparation; USB startup can delay the actual audio start, and scheduling is not sample-accurate.

The server's IANA time zone is captured in SQLite at initial setup and displayed in the form. Existing schedules retain that basis if the host time zone later changes. Recurrence uses `jscalendar-kit`; DST gaps and folds follow its Jiff-compatible resolution. Runtime timestamps and transition history are UTC.

Schedules are stored as validated JSCalendar Events, without a cron conversion. The next two years are checked at registration, on edits and daily. Later conflicts put the more recently registered schedule into Needs attention. Change its dates and save to resolve a timing conflict. If different reception or encoding settings are needed, create a new schedule instead. This is a rolling reservation check, not a guarantee for every future occurrence of an indefinite rule.

Scheduled recording requires an unambiguous device with a stable serial identity. A missing or ambiguous device is never replaced by another receiver. Existing schedules only allow changing their start, recording length, recurrence and end conditions. Their names, devices, reception parameters and audio formats are fixed, including through the API. The edit form shows a notice that the original reception parameters will be used, without displaying the bundle. Deleting or editing a schedule affects future runs; an active run keeps its original settings, name and end time. Recorded data remains until separately deleted.

## Shared reception and priority

Different devices can record independently. Overlapping recordings on one device share its I/Q capture but demodulate independently. Their occupied channel bandwidths must fit within the usable capture width, and Gain, Tuner AGC and PPM must agree. A connected chain of overlapping runs must fit one fixed RF configuration, even when its first and last runs do not directly overlap. New reservations overlapping an active run must fit the already locked capture.

Recording takes priority over listening. A listener outside the recording capture keeps its selected frequency and is suspended with a notification. It can tune inside the available range, or resume when that frequency becomes available again. An explicit Stop is not automatically undone. Compatible listeners continue; RF configuration controls are locked while recording.

Scheduled recording takes priority over an incompatible manual recording. The UI shows its planned cutoff. Creating or deleting a reservation updates that cutoff, and the scheduler stops the manual recording before starting the reservation.

## Managing data and failures

Schedules and Recordings use independent, server-side pages of 50 records. Table timestamps follow your browser’s language conventions in the recording server’s time zone; the interface labels remain English. In Schedules, Next shows the next validated future recording; it advances when an occurrence starts and displays a dash when none is planned. Downloads stream from the recording server and support HTTP Range requests. Downloading through a relay does not load the entire file into memory.

One-time schedules disappear after their scheduled end, and recurring schedules disappear after their end date in the server's saved time zone. A schedule stays visible while its recording is active or finalizing. The list and its page count update automatically; hiding a schedule does not delete its saved definition, history or recorded audio. Recurring schedules without an end date remain visible.

Stop finalizes the file before making it downloadable. A capture failure can leave playable partial audio, accompanied by its failure reason. Unfinalized files are marked Incomplete and are not offered as valid downloads. Delete is unavailable for a file still being written. File deletion is retryable across process interruptions.

A graceful process shutdown finalizes available audio and marks its run Interrupted. An unexpected restart marks unfinished work Interrupted and unfinalized files Incomplete. Neither a partial scheduled run nor elapsed reservations are automatically resumed; execution continues with the next future occurrence.

The native recorder has a separate bounded queue before the browser's 200 ms pacing pool. Browser connection loss, acknowledgements and downstream I/Q drops do not control it. USB loss, encoding errors, disk errors and recording queue overflow are reported as failures rather than successful recordings.
