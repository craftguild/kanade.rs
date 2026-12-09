# Listening controls

The goal is to make reception adjustable without requiring one particular receiver model.
The UI ships in English; its message catalog and provider are the extension point for future locales.
Cards, buttons and dropdowns use violet/slate colors, component-local Tailwind utilities and IBM Plex Mono.

## Start with a known signal

Connect a compatible receiver and an antenna suitable for the target frequency, choose a demodulation mode, enter the frequency in Hz and start reception.
Listen handles connection and applies the selected settings; Stop stops this UI and releases the receiver when no other UI remains attached, keeping the last spectrum/waterfall visible until the next start.
The display uses twelve digits, such as 000.080.000.000 Hz for 80 MHz or 001.000.000.000 Hz for 1 GHz.
Click the upper half of a digit to add its place value, or the lower half to subtract it; focused digits also respond to Arrow Up/Down.
Use Edit frequency to type either plain integer Hz or the same dot-separated groups; Enter applies and Escape cancels.
The input range is 100000–1766000000 Hz, with actual reception dependent on the receiver.
Use Wideband FM for broadcast FM, Narrowband FM for narrow FM, Amplitude modulation for AM broadcasts or airband, and Upper/Lower/Double sideband for the appropriate signal.
Continuous wave converts a carrier near the selected frequency into a 700 Hz audio tone.
Raw I/Q monitors the selected complex baseband as resampled left-I/right-Q audio; use Rec with I/Q (RAW) to save the full source capture.
Display span starts at 2000 kHz; Full capture follows the actual capture width. This changes the view without changing USB acquisition rate.
The spectrum shows the pointer frequency in a tooltip; clicking selects that displayed value, and the center button requests an RF-center change from the source, which recalculates a shared center that retains every subscribed channel.
One listener centers exactly on the selected frequency; with peers, the source uses the nearest feasible RF center.
All UIs receive the resulting capture configuration, and both plots keep their display window inside the actual data.
The device selector receives discovery changes through a GraphQL subscription in server-backed mode, or browser USB events in standalone, with no manual refresh required.
Device selection occupies the first row of the reception card, with frequency and actions below; phone widths place frequency and actions on separate rows.
Receiver controls and the display group use a 1:2 split above phone widths.
The display group orders Audio levels, spectrum, waterfall and the three signal/audio/drop cards from top to bottom.
Direct entry and digit controls retain 1 Hz precision, and changing frequency preserves the selected mode.

Settings, frequency, selected device, volume and spectrum view are saved in browser-local storage.
Reloading restores these preferences without restarting reception.
The source publishes tuning limits as other UIs tune or leave; the listening UI omits the inline range caption.
One listener can select across hardware coverage; multiple listeners must fit their channel bandwidths inside one shared capture window.
Selections outside that range show a message and preserve the previous channel.

## Source

Open Settings with the wrench after the frequency stepper; click the translucent black backdrop or upper-right close button to dismiss the modal.
Gain and tuner AGC are grouped with PPM correction, RF-center offset and software I/Q processing controls.
Try tuner AGC first; manual gain can help distinguish a weak signal from overload.
PPM correction compensates frequency error and should be adjusted against a known reference.
Direct sampling, Bias T and RTL AGC are omitted from both UI and control API because they expose board- or chip-specific operations.

Offset tuning moves the RF center away from the selected channel and brings the channel back in software.
Automatic selection preserves the current RF center when possible, otherwise moves it to cover all subscribed channels; a lone listener prefers a quarter-rate offset when retuning.
Manual accepts an explicit offset in Hz; Off requests the selected frequency as RF center.
Gain, PPM and explicit RF-center settings are shared: only the first attached UI controls them, with control transferring when it leaves.
Other UIs see current RF values with these controls disabled; their demodulation and software I/Q settings remain independent.
Capture rate is automatic: 75% of a known source maximum, or 2.00 MS/s when unknown.
The RTL adapter uses its 3.2 MS/s driver limit and captures at 2.4 MS/s; this limit is not measured separately for each dongle.
Decimation reduces the processing rate with filtering; Automatic selects a rate suitable for the demodulator, and choices too low for the selected bandwidth are disabled.
IQ correction removes DC and adapts channel imbalance; Invert IQ swaps I and Q when the input spectrum is reversed.

Capability values have three states: supported, unsupported, or unknown.
A known unsupported feature is greyed out; shared RF controls are also disabled for non-controller UIs.
An unknown feature remains selectable and can be ignored by a source that cannot apply it; a checked control records the request, not independent confirmation of a physical effect.

## Radio

Match bandwidth to the signal: a narrower filter reduces adjacent-channel noise but can remove useful audio if set too narrowly.
WFM supports optional 50/75 µs de-emphasis and an Audio mode dropdown: Auto blends stereo according to source pilot quality, Mono outputs the sum channel, and Force Stereo keeps full separation while the pilot is synchronized.
Both stereo policies fall back to mono when synchronization is unavailable; mono-only demodulators display Mono.
Selecting Mono does not stop the raw pilot/sideband observations used by noise reduction.
Signal-power squelch opens above its threshold; FM noise-power squelch opens below its threshold.
Start with squelch Off when locating a weak signal.
Noise reduction uses the shared Rust DSP: FM multiplex spectral suppression before stereo decoding, and impulse-noise blanking in other modes.
In FM it estimates the frequency-dependent hiss level outside the program bands, then attenuates noisy spectral bins with overlapping windows and smoothed gains.
The stereo pilot and difference signal remain part of the processing path; enabling reduction does not force mono.
Reduction can soften weak detail, and a poor RF signal still needs better tuning, gain or antenna reception.
The [DSP design](../design/dsp.md) describes the algorithm sources, mono/stereo paths and preservation limits.
High/Low pass apply audio filters after resampling and can be switched off independently.

## Diagnose silence or interruptions

Check that reception is running, the mode and frequency are appropriate, and volume is nonzero.
Disable squelch and optional filters while locating a signal, then narrow bandwidth and adjust gain as needed.
The separate Levels section shows decoded left/right RMS levels before volume and independent peaks in dBFS.
Peaks hold for 0.5 seconds, then fall at 18 dB/s; live bars follow the audio with a short attack and release.
Dropped I/Q blocks appears as the third card beside Signal and Audio; audio underruns and dropped audio buffers remain internal diagnostics.
The full connection/audio diagnostics panel is hidden; receiver transition history remains available through the receiver API.
The native server, or standalone browser controller, first accumulates a 200 ms I/Q pool, then delivers small paced chunks independently of USB read sizes.
If the pool runs short, delivery pauses until 200 ms is available again; this intentionally favors continuity over minimum latency.
The target is a sample-duration threshold, so startup can also include a USB completion's granularity and the browser's audio/output buffering.
IQ acquisition and PCM playback do not by themselves establish that a particular broadcast is intelligible; listening quality still requires a suitable RF signal and human verification.
