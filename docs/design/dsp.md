# DSP methods and references

The portable [kanade-dsp crate](../../crates/dsp/src/lib.rs) owns signal processing for both the browser Wasm worker and native recording.
The browser USB driver supplies raw I/Q to the Wasm receiver.

## Signal path and method sources

| Stage and implementation | Method and source | kanade-specific choices |
| --- | --- | --- |
| [RF translation and demodulation](../../crates/dsp/src/lib.rs) | Complex frequency translation, AM envelope detection, conjugate-product FM phase discrimination and real-part SSB detection; background in M. E. Frerking, *Digital Signal Processing in Communication Systems* (1994), ISBN 9780442016166 ([bibliographic record](https://openlibrary.org/works/OL3932114W/Digital_signal_processing_in_communication_systems)). | FM uses `arg(x[n] * conj(x[n-1]))` scaled by sample rate and nominal deviation; CW adds a 700 Hz oscillator, and raw mode monitors I/Q as two audio channels. |
| [DSB carrier recovery](../../crates/dsp/src/lib.rs) | Costas-style suppressed-carrier phase recovery; J. P. Costas, [Synchronous Communications](https://doi.org/10.1109/JRPROC.1956.275063), *Proceedings of the IRE* 44(12), 1713–1718 (1956). | A bounded phase update from the squared rotated complex sample drives the DSB detector; this is a simplified digital loop. |
| [Channel filters and decimation](../../crates/dsp/src/filters.rs), [sideband filtering](../../crates/dsp/src/processing.rs) | Blackman-windowed sinc FIR design and complex modulation; S. W. Smith, [chapter 16: Windowed-Sinc Filters](https://www.dspguide.com/ch16.htm), with multirate background in Frerking. | Normalized taps, cascaded factor-two decimation and a translated complex FIR select the requested channel/sideband. Tap counts and cutoffs belong to this receiver. |
| [Audio filtering and resampling](../../crates/dsp/src/audio.rs), [one-pole filters](../../crates/dsp/src/processing.rs) | FIR anti-alias filtering, linear interpolation and single-pole recursive filters; Smith, [chapter 19: Recursive Filters](https://www.dspguide.com/ch19.htm), and Frerking's multirate background. | The output follows the destination audio rate; de-emphasis, optional audio cutoffs, envelope gain and clipping have receiver-specific settings. |
| [Spectrum](../../crates/dsp/src/spectrum.rs) | Hann-window spectral analysis; Smith, [chapter 9: Applications of the DFT](https://www.dspguide.com/ch9.htm). FFT execution uses [RustFFT](https://docs.rs/rustfft/6.4.1/rustfft/). | A 4096-bin FFT is shifted and normalized by the window sum, with magnitudes expressed in relative dBFS. The waterfall projects these bins; it does not imply calibrated RF power. |
| [FM stereo and de-emphasis](../../crates/dsp/src/audio.rs) | [ITU-R BS.450-4 (2019)](https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.450-4-201910-I!!PDF-E.pdf), sections 1.2 and 2.2: 50/75 µs emphasis, 19 kHz pilot, suppressed 38 kHz difference carrier and sum/difference matrix. | Pilot tracking, lock thresholds and stereo blend are local receiver choices; pilot failure falls back to mono. |

I/Q DC removal and imbalance correction, squelch, envelope gain, meters and impulse blanking use receiver-specific running statistics, one-pole smoothing and bounded gains.
Non-FM impulse blanking substitutes the last accepted complex sample when power exceeds the tracked threshold.

## FM noise-reduction sources

| Source | Use and limits |
| --- | --- |
| ITU, [Handbook on Satellite Communications, third edition (2002)](https://www.itu.int/dms_pub/itu-r/opb/hdb/R-HDB-42-2002-PDF-E.pdf), section 4.1.3 | Physical background for FM discriminator and threshold noise. Guard-band fitting and bounds are receiver adaptations. |
| T. Gerkmann and R. C. Hendriks, [Unbiased MMSE-Based Noise Power Estimation With Low Complexity and Low Tracking Delay](https://doi.org/10.1109/TASL.2011.2180896), *IEEE TASLP* 20(4), 1383–1393 (2012); [author manuscript](https://sps.ewi.tudelft.nl/pubs/gerkmann_unbiasedMMSE_TASL2012.pdf) | Equations 18 and 22–24 supply soft signal-presence probability and noise-power tracking in the shared audio-rate main-program path. FM reference-band priors, bounds and contamination guards are local. |
| Y. Ephraim and D. Malah, [Speech Enhancement Using a Minimum Mean-Square Error Log-Spectral Amplitude Estimator](https://doi.org/10.1109/TASSP.1985.1164550), *IEEE ASSP* 33(2), 443–445 (1985); [author manuscript](https://malah.net.technion.ac.il/files/2017/08/Ephraim_Speech_Enhancement_Minimum_ASSP85.pdf) | Decision-directed SNR and log-spectral amplitude reconstruction in the main-program path. Gain floors, persistent-signal protection and FM/music integration are local. |
| I. A. McCowan and H. Bourlard, [Microphone Array Post-filter based on Noise Field Coherence](https://publications.idiap.ch/downloads/reports/2001/rr01-40.pdf), IDIAP report 01-40, revised December 2002; journal version in *IEEE Speech and Audio Processing* 11(6), 709–716 (2003) | Reviews Zelinski auto/cross-spectral estimation and Wiener postfiltering. The stereo protector adapts that principle to redundant pilot-aligned FM sidebands, assuming approximately uncorrelated sideband noise. |
| M. Azarpour and G. Enzner, [Binaural noise reduction via cue-preserving MMSE filter and adaptive-blocking-based noise PSD estimation](https://doi.org/10.1186/s13634-017-0485-9), *EURASIP J. Adv. Signal Process.* 2017:49 | Background on spatial-cue preservation and common gains. |
| C. Breithaupt, T. Gerkmann and R. Martin, [Cepstral smoothing of spectral filter gains for speech enhancement without musical noise](https://uol.de/f/6/dept/mediphysik/ag/speech/download/paper/breithaupt_gerkmann_martin_cepstralSmoothing_spl2007.pdf), *IEEE Signal Processing Letters* (2007) | Background on short-lived spectral outliers and musical noise. The receiver uses temporal power and gain smoothing. |

[Verification](verification.md) describes automated coverage and I/Q replay.

## Mode-specific reduction

The [NR composition](nr-pipeline.md) connects independently testable Rust method crates through `nr-core` frames and a common stage interface.
The original I/Q view remains immutable; the active complex, multiplex or spectral signal has a declared domain and sample clock.
The receiver constructs and validates stage order once, and reconfiguration discards all transient recurrence.
Native recording and browser Wasm use the same compositions.

| Crate | Responsibility |
| --- | --- |
| `nr-core` | Frames, original I/Q, typed observations, dependency validation and reset contract |
| `nr-spectral` | Bounded STFT/overlap-add, RF observations, raw pilot tracking and aligned reconstruction |
| `nr-fm-physics` | Difference-response noise model and qualified reference observations |
| `nr-spp` | Linear-power Gerkmann–Hendriks signal-presence/MMSE noise tracking |
| `nr-log-mmse` | Ephraim–Malah reconstruction and explicitly local preservation policy |
| `nr-cross-spectrum` | Preservation evidence from actually received redundant DSB sidebands |
| `nr-impulse` | Complex-input impulse substitution |
| `us6738610b1` | Pilot-synchronous quadrature noise observation |

The [method sources](../ip/README.md) map the implemented methods to their publications and receiver-specific adaptations.

### WFM reference bands and main-program estimation

The model fits discriminator-noise slope in 60–74 kHz using the squared finite-difference response.
References at 25–33 and 43–51 kHz support a bounded flat component when mirrored evidence does not indicate occupied DSB content.
An absent pilot does not establish that these sidebands are empty.
Mirrored complex products observe DSB structure without claiming carrier recovery.

The long MPX analysis supplies a noise prior without applying main gain.
The shared audio-rate main path uses linear-power soft signal-presence noise tracking and decision-directed log-spectral amplitude gains.
Explicit prior bounds, amplitude floors and persistent-signal protection preserve quiet partials.
A bounded 150 Hz upper gain envelope is blended halfway with protected targets to soften narrow features; analytic per-bin history is retained separately.

### WFM stereo processing

The short MPX difference-band path uses noise-referenced attenuation with sum/side and redundant-sideband cross-spectral protection.
Standard WFM stereo limits attenuation by flooring the 23–53 kHz difference-band amplitude targets at 0.18 before gain smoothing.
It relaxes the resulting high-frequency difference attenuation by up to 1 dB, symmetrically around the 38 kHz carrier and capped at unity gain.
The recovery rises with a cosine taper from 3.5 to 5.5 kHz of difference-audio frequency and returns to zero from 14.5 to 15.5 kHz.
Signed cross spectra and current evidence can relax suppression without synthesizing content or exceeding unity gain.
Raw tracker phase aligns the observed sidebands; a rounded FFT-bin pilot does not establish source synchronization.
The tracker phase is cosine-referenced at 19 kHz; the corresponding 38 kHz difference carrier is `-sin(2 theta)`, following ITU-R BS.450-4 section 2.2.2.5.
Stereo decoding, quadrature noise observation and signed sideband evidence use the same phase convention through `nr-core`.
The approximately independent sideband-noise assumption can fail under interference.

With NR enabled in Auto or Force Stereo, the decoder also mixes time-aligned unattenuated MPX into in-phase and quadrature difference audio using the same carriers and stereo fade.
After resampling, the decoder blends in audio-rate difference restoration as pilot-normalized quadrature noise rises.
The restoration uses a fixed spectral profile and up to 4.5 dB of additional attenuation in four bands from 300 Hz to 3.2 kHz.
It smooths power estimates over 0.55 s and gain changes over 0.60 s.
It subtracts noise correlated with the quadrature reference and uses the sum to preserve coherent difference content.
Both effects taper in from 7.5 kHz and taper out by 15.5 kHz or the audio limit plus 500 Hz, whichever is lower.
The main NR relaxes attenuation around 12–15 kHz under pilot lock, and the high difference path compensates part of the audio FIR's roll-off.
Both treble transitions are tapered, and the existing output filters and de-emphasis apply.

### Quadrature noise observation

The [quadrature detector](../../crates/us6738610b1/src/lib.rs) implements coherent mixing, restricted lowpass filtering, squaring and averaging from [US6738610B1](https://patents.google.com/patent/US6738610B1/en).
Its fixed digital filter, selected observation bandwidth and leakage qualification are local choices.
The raw pilot phase applies to the same sample being mixed.
The detector supplies a noise variance and usable/unavailable status; it does not select Audio mode or manufacture lock.
The FM model converts qualified variance to its own window/power units before using it as an additional noise observation.
The reported model components and observation status remain relative receiver diagnostics, not calibrated RF measurements.

### Integration and limits

WFM reconstructs complementary main/pilot and higher multiplex regions with long 4096-sample and short 512-sample windows, both at 75% overlap.
The short output is aligned to the long output before addition; main-program estimation does not switch with pilot lock.
Source pilot validity is delayed to match the samples reaching the stereo decoder.
WFM/NFM/AM/DSB/USB/LSB/CW apply the same minimum-statistics, SPP and Log-MMSE main-audio suppression after band limiting, de-emphasis, resampling and output filters, before AGC/squelch/clipping.
WFM retains its noise model as a source-clock-aligned PSD prior; unavailable priors use the audio estimator.
Non-FM modes retain input impulse substitution.
The main stage delays the difference signal by the same amount as the sum. WFM stereo restoration adds its own preceding sample delay to both channels.
The common audio window is the next power of two at or above 16 ms, with 75% overlap and a 100 ms estimator warmup.
It is 1024 samples at 48 kHz, adding 21.33 ms to any upstream NR reconstruction delay.
[The pipeline contract](nr-pipeline.md#common-main-audio-nr) defines evidence units, source clocks, PSD conversion and resampling approximations.
Raw bypasses all NR processing.
NR OFF adds no NR reconstruction delay.
All buffers are bounded and reset with receiver reconfiguration or generation discontinuity.

## Audio policy and available observations

WFM has one demodulator with independent `AudioMode`: Auto, Mono or Force Stereo.
Mono retains raw pilot, sideband and quadrature observations even though it outputs the sum channel.
The decoder requires source and output synchronization to agree.
Auto scales the difference contribution with source pilot confidence, Force Stereo requests unity while synchronized, and Mono requests zero.
The decoder smooths the blend with a 30 ms time constant.
Both stereo policies fall back without synchronization.

The shared typed [observation context](../../crates/nr-core/src/observations.rs) distinguishes unavailable data from measured low confidence.
RF sidebands and FM multiplex sidebands carry separate domain tags and are not interchangeable.
RF sideband measurements do not establish an FM pilot or C-QUAM synchronization.
Noise and quadrature estimates describe their sampling domain and power convention.

### AM stereo

The shared Rust receiver decodes C-QUAM in AM mode using the envelope for the sum channel and carrier-synchronous quadrature recovery with cosine correction for the difference channel.
The equations and nominal 5% 25 Hz identifier follow [ISED BTS-1-1](https://ised-isde.canada.ca/site/spectrum-management-telecommunications/en/official-publications/standards/broadcasting-equipment-standards/broadcasting-specifications-and-standards-bts-bs/bts-1-1-am-broadcasting-stereophonic-operation), sections 3.4 and 3.7.
A narrow notch removes the identifier from the audible difference channel.
Carrier-loop coefficients, pilot thresholds, qualification time and 30 ms blend smoothing are local receiver choices.
Auto requires a qualified identifier and carrier synchronization; Force Stereo requires carrier synchronization but bypasses identifier detection; Mono emits the sum channel.
`Receiver::am_stereo_observation()` reports raw carrier lock, pilot amplitude, confidence and identifier lock independently of Audio mode and NR.
It does not reuse the FM pilot phase or quadrature-noise fields.
Raw observations precede impulse substitution, and invalid cosine correction or a missing carrier cannot produce unbounded division.
Carrier/pilot filters and blend state reset on receiver reconfiguration and generation discontinuities.
The browser controls and native recording snapshots preserve AM Audio mode; both use this receiver implementation.
Ordinary monophonic AM without a qualified quadrature identifier remains dual mono in Auto.
With NR enabled, baseband difference attenuation uses minimum statistics, SPP and Log-MMSE on the unblended difference spectrum before the stereo matrix.
The sum passes at unity gain with a matching delay before reaching the shared main-audio NR.
Main NR remains active when stereo synchronization is lost.
Side gain application requires usable stereo output and estimator warmup; forced Mono retains observations and stops side attenuation.
Blend controls and M/D reconstruction have matching delays.

## NR diagnostics

`nr_status()` and `nr_transitions()` expose main/side application, added NR delay and the latest 128 changes with epoch, sequence and source sample position.
These transient diagnostics reset on reconfiguration and are separate from raw signal observations.
