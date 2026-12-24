# NR pipeline contract

The portable receiver owns one NR composition for each modulation family.
Method implementations are independent Rust crates; USB, protocol, browser and recording ownership stay outside them.
[Implemented methods](../ip/methods.md) identify the source equations and receiver adaptations.

## Frames and composition

Each stage in an `nr-core` pipeline implements `Stage` and receives a mutable `Frame`.
The frame retains immutable original unsigned-eight-bit I/Q with its source rate and absolute input position, alongside the active complex, multiplex or spectral signal.
The original I/Q view covers the input span available to the current stage invocation.
A stage needing earlier samples owns a bounded history.
Rates, receiver epoch, active sample position and algorithmic delay are explicit; timestamps from different domains must not be compared as bare sample counts.
The frame delay counts processing added inside the NR pipeline; upstream channel/decimation filters and downstream audio/device buffering are separate latency contributions.

Stages declare their domain, required data, produced data and invalidated derivations.
Composition validates these declarations before reception starts, and dispatch preserves the listed order.
Rate, FFT size and hop must also agree between connected stages.
Data invalidated by a modifying stage must be produced again before a later consumer can run.
Gain application is an explicit stage: it changes the current spectrum and propagates its squared gain to the current power/noise estimates, so a following effect operates on processed data.
Method-owned recurrence is separate from these frame-local derived buffers.
Missing synchronization or unusable observations are measurements of availability, not malformed graph connections or zero noise.

Rust composition code selects the order; receiver controls retain NR on/off and an independent Audio mode.
Method crates depend on the frame contract and numerical utilities rather than `kanade-dsp` or platform services.

## WFM processing

```mermaid
flowchart LR
    IQ[Original I/Q reference] --> FM[FM discriminator]
    FM --> Pilot[Raw pilot observation]
    Pilot --> Q[US6738610B1 observation]
    Q --> Main[Long main-region analysis]
    Q --> Side[Short difference-region analysis]
    Main --> ModelM[FM noise model]
    Side --> ModelS[FM noise model]
    ModelS --> Cross[Received sideband protection]
    Cross --> GainS[Apply gain]
    Main --> Sum[Aligned reconstruction]
    GainS --> Sum
    Sum --> Audio[Stereo decoding and Audio mode]
    Audio --> Filter[Audio filtering, de-emphasis and resampling]
    ModelM --> Evidence[Aligned noise prior]
    Filter -->|Auto or Force Stereo| Restore[Audio-rate difference restoration]
    Restore --> MainNR[Common main-audio NR]
    Filter -->|Mono| MainNR
    Evidence --> MainNR
    MainNR --> Output[AGC, squelch and clipping]
```

Both analysis paths retain the same immutable original-I/Q reference through their frames.
The quadrature detector contributes observations to the FM noise model.

Raw pilot observations precede denoising and remain available for Mono output.
The [US6738610B1 detector](https://patents.google.com/patent/US6738610B1/en) uses the tracker phase at each input sample.
Its in-phase and quadrature lowpass paths share their transfer function; squared/averaged quadrature output supplies a noise observation, with lock and signal-leakage qualification.
It does not establish stereo synchronization or reconstruct missing audio.

WFM separates long-window main-program processing from short-window difference-band processing.
The long path observes noise and reconstructs the main/pilot region without applying main attenuation; the short path attenuates the complementary higher multiplex region, with matching delays before addition.
The main estimator runs independently of pilot lock.
WFM uses 4096/512 sample analysis windows and 75% overlap.
NFM passes its discriminator output to the common audio path without MPX-domain attenuation.
AM/DSB/USB/LSB/CW retain the complex-input impulse composition before the common audio path.
Raw bypasses NR.
Forced Mono stops side gain application while raw observations continue.

The FM decoder uses source and decoder pilot synchronization to select stereo output.

## WFM stereo restoration

With NR enabled, WFM Auto and Force Stereo run [`SideRestoration`](../../crates/dsp/src/wfm_nr.rs) after resampling and before the common main pipeline.
This processor receives stereo audio, in-phase and quadrature references, the mute decision and `AudioNrContext` directly.
The references use the same delayed, unattenuated MPX samples, pilot carriers and stereo fade as the decoder.
Correction requires pilot lock for at least 95% of the analysis window.
Pilot-normalized quadrature power controls the blend and additional attenuation in four bands from 300 Hz to 3.2 kHz.
The high difference region uses a bounded imaginary cross spectrum for correlated-noise subtraction and a coherence-gated sum predictor.
The `MainTreble` stage in the common pipeline tapers main attenuation toward unity around 12–15 kHz under pilot lock.
The correction uses a 75%-overlap window sized to the next power of two at or above 40 ms.
At 48 kHz its 2048-sample delay adds 42.67 ms to both channels and their aligned evidence and mute state.
The delay stays fixed across changes in pilot lock and correction strength.

## Common main-audio NR

WFM/NFM/AM/DSB/USB/LSB/CW share main suppression after audio band limiting, de-emphasis, resampling and optional audio filters, before AGC, squelch and clipping.
The sum `(L+R)/2` is suppressed; the difference `(L-R)/2` receives the same delay before reconstruction.
The main path uses a bounded minimum-statistics prior, SPP noise tracking and Log-MMSE targets followed by shared gain application.
The prior uses eight 200 ms minimum windows, 40 ms smoothing and local tonal protection; these are receiver adaptations inspired by Martin (2001), not a reproduction of his optimal smoothing and bias estimator.
It does not require an initial silent recording.
The analysis window is the next power of two at or above 16 ms and uses 75% overlap, unity reconstruction during 100 ms warmup and one-window algorithmic delay.
The initial Log-MMSE amplitude floor is 0.2, prior memory is 100 ms and gain opening/closing times are 2/25 ms.
At 48 kHz the window is 1024 samples and adds 21.33 ms; upstream WFM and C-QUAM reconstruction delays are additional.
NR OFF and Raw bypass this stage.

`AudioNrContext` carries the source epoch, sample clock and upstream/FIR delay together with the audio position/rate, qualified noise prior and synchronization evidence.
The WFM prior converts square-root-Hann periodograms to one-sided PSD using `4 / (sample_rate * fft_size)`.
A bounded history selects an already available observation for the delayed audio epoch; unavailable, future, expired or different-generation priors are not used.
The PSD adapter includes the FIR response, discrete de-emphasis, interpolation phase-averaged power, alias folding and output filter response before conversion to the audio FFT scale.
Minimum statistics supplies the fallback when no qualified prior is available.
The adapter's finite mean over 1024 interpolation phases is a receiver approximation.
Difference samples, source context and mute decisions are delayed with main reconstruction.

## C-QUAM difference processing

Impulse substitution admits a sustained level rise after eight substituted samples instead of suppressing a returning program indefinitely.

C-QUAM analyzes the unblended, demodulated difference signal before the stereo matrix and shared audio filters.
It reuses the minimum-statistics prior, SPP noise tracking, Log-MMSE gain and gain smoothing with state dedicated to the difference signal.
The sum and blend control receive the full difference-window delay before the matrix.
Side attenuation requires valid stereo output and 100 ms of carrier-qualified warmup.
Mono keeps the detector and qualified difference estimation active with unity side gain.
Carrier loss clears the difference estimator and gain history and restarts the warmup.
The shared Rust receiver applies the same composition in native and Wasm builds.

## Lifetime and failure

Stage histories, overlap buffers, estimates and measurements are bounded receiver-local state.
Reconfiguration and discontinuities replace/reset the entire composition; an epoch and positions identify the new processing interval.
Source and decoder pilot validity are aligned with the samples reaching output.
NR application has a separate bounded 128-entry transition history with sequence, epoch, source sample position and previous/current main/side decisions.
Initial entries have no previous state; repeated decisions do not append entries.
Reconfiguration clears this history along with recurrence.
Filter recurrence, warmup and diagnostic decisions are transient receiver state.

Reject unsupported geometry or invalid stage order at construction.
Runtime observation unavailability disables only its contribution, with an explicit diagnostic value; it must not introduce stale estimates from another epoch.
