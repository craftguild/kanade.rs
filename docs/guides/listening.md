# Listening controls

## Start with a known signal

Connect a compatible receiver and an antenna suitable for the target frequency, choose a demodulation mode, enter the frequency in Hz and start reception.
Listen connects and applies the selected settings.
Stop ends listening in this UI and keeps the last spectrum and waterfall visible until the next start.
The receiver stays open while another session or recording uses it.
During reception, a visible browser tab or installed app requests a [screen wake lock](https://developer.mozilla.org/en-US/docs/Web/API/Screen_Wake_Lock_API) to prevent automatic screen sleep.
Stopping, suspending or hiding the receiver releases the lock.
The app requests it again when visible reception resumes.
Playback continues if the browser lacks support or the operating system denies the request.
The display uses twelve digits, such as 000.080.000.000 Hz for 80 MHz or 001.000.000.000 Hz for 1 GHz.
Click the upper half of a digit to add its place value, or the lower half to subtract it; focused digits also respond to Arrow Up/Down.
Use Edit frequency to type either plain integer Hz or the same dot-separated groups; Enter applies and Escape cancels.
The input range is 100,000–1,766,000,000 Hz, subject to the receiver's tuning range.
Use Wideband FM for broadcast FM, Narrowband FM for narrow FM, Amplitude modulation for AM broadcasts or airband, and Upper/Lower/Double sideband for the appropriate signal.
Continuous wave converts a carrier near the selected frequency into a 700 Hz audio tone.
Raw I/Q monitors the selected complex baseband as resampled left-I/right-Q audio; use Rec with I/Q (RAW) to save the full source capture.
Display span starts at 2048 kHz.
Full capture follows the actual capture width.
Display span affects the plots while the USB acquisition rate stays fixed.
Below 40 rem of viewport width (normally 640 CSS pixels), the spectrum, waterfall and level meters update at up to 15 fps to reduce processing load.
At 40 rem and wider, they target 60 fps.
The browser and installed app switch automatically as the window changes size or the device rotates.
The spectrum shows the pointer frequency in a tooltip; clicking selects that displayed value, and the center button requests an RF-center change from the source, which recalculates a shared center that retains every subscribed channel.
One listener centers exactly on the selected frequency; with peers, the source uses the nearest feasible RF center.
All UIs receive the resulting capture configuration, and both plots keep their display window inside the actual data.
The device selector updates when receivers become available or disappear.
Direct entry and digit controls retain 1 Hz precision, and changing frequency preserves the selected mode.

Settings, frequency, selected device, volume and spectrum view are saved in browser-local storage.
Reloading restores these preferences without restarting reception.
One listener can select across hardware coverage; multiple listeners must fit their channel bandwidths inside one shared capture window.
Selections outside that range show a message and preserve the previous channel.

## Source

Open Settings with the wrench next to the frequency controls.
Gain and tuner AGC are grouped with PPM correction, RF-center offset and software I/Q processing controls.
Try tuner AGC first; manual gain can help distinguish a weak signal from overload.
PPM correction compensates frequency error and should be adjusted against a known reference.
Direct sampling, Bias T and RTL AGC are unavailable.

Offset tuning moves the RF center away from the selected channel and brings the channel back in software.
Automatic selection preserves the current RF center when possible, otherwise moves it to cover all subscribed channels; a lone listener prefers a quarter-rate offset when retuning.
Manual accepts an explicit offset in Hz; Off requests the selected frequency as RF center.
Gain, PPM and explicit RF-center settings are shared: only the first attached UI controls them, with control transferring when it leaves.
Other UIs see current RF values with these controls disabled; their demodulation and software I/Q settings remain independent.
Capture rate is automatic: 75% of a known source maximum, or 2.048 MS/s when unknown.
The RTL adapter uses its 3.2 MS/s driver limit and captures at 2.4 MS/s; this limit is not measured separately for each dongle.
Decimation reduces the processing rate with filtering; Automatic selects a rate suitable for the demodulator, and choices too low for the selected bandwidth are disabled.
IQ correction removes DC and adapts channel imbalance; Invert IQ swaps I and Q when the input spectrum is reversed.

Capability values have three states: supported, unsupported, or unknown.
A known unsupported feature is greyed out; shared RF controls are also disabled for non-controller UIs.
An unknown feature remains selectable and can be ignored by a source that cannot apply it; a checked control records the request, not independent confirmation of a physical effect.

## Radio

Match bandwidth to the signal: a narrower filter reduces adjacent-channel noise but can remove useful audio if set too narrowly.
WFM and AM offer Auto, Mono and Force Stereo.
WFM Auto adjusts stereo width using pilot confidence, and Force Stereo requests full separation while synchronized.
WFM smooths changes in stereo width with a 30 ms time constant, including the fade to mono when pilot lock is lost.
AM Auto requires a synchronized carrier and a qualified C-QUAM identifier, while Force Stereo requires carrier synchronization.
Auto and Force Stereo fall back to mono without the required synchronization.
Mono plays the sum channel, and mono-only demodulators display Mono.
WFM also offers optional 50/75 µs de-emphasis.
Signal-power squelch opens above its threshold; FM noise-power squelch opens below its threshold.
Start with squelch Off when locating a weak signal.
Noise reduction is off by default.
When enabled, it processes the main audio after demodulation, filtering and resampling.
WFM stereo also reduces noise in the FM multiplex and uses a quadrature reference to restore the audio difference signal after resampling.
C-QUAM reduces noise in the difference signal before forming the left and right channels.
AM, sideband and CW modes apply input impulse blanking.
Raw I/Q bypasses noise reduction.
Noise reduction can soften weak audio detail.
See the [DSP design](../design/dsp.md) for algorithm sources and processing order.
High-pass and low-pass audio filters can be configured independently.

## Diagnose silence or interruptions

Check that reception is running, the mode and frequency are appropriate, and volume is nonzero.
Disable squelch and optional filters while locating a signal, then narrow bandwidth and adjust gain as needed.
The separate Levels section shows decoded left/right RMS levels before volume and independent peaks in dBFS.
Peaks hold for 0.5 seconds, then fall at 18 dB/s; live bars follow the audio with a short attack and release.
Dropped I/Q blocks reports application-level drops next to Signal and Audio.
The native server, or standalone browser controller, first accumulates a 200 ms I/Q pool, then delivers small paced chunks independently of USB read sizes.
If the pool runs short, delivery pauses until 200 ms is available again; this intentionally favors continuity over minimum latency.
The target is a sample-duration threshold, so startup can also include a USB completion's granularity and the browser's audio/output buffering.
Levels and drop counters report digital processing activity in relative units.
