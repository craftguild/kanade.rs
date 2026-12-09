# DSP methods and references

The portable [kanade-dsp crate](../../crates/dsp/src/lib.rs) owns signal processing for both the browser Wasm worker and native recording.
The browser USB driver supplies raw I/Q; JavaScript does not demodulate it.
The references below identify mathematical methods and background, rather than claiming that every paper's complete system or evaluation is reproduced.

## Signal path and method sources

| Stage and implementation | Method and source | kanade-specific choices |
| --- | --- | --- |
| [RF translation and demodulation](../../crates/dsp/src/lib.rs) | Complex frequency translation, AM envelope detection, conjugate-product FM phase discrimination and real-part SSB detection; background in M. E. Frerking, *Digital Signal Processing in Communication Systems* (1994), ISBN 9780442016166 ([bibliographic record](https://openlibrary.org/works/OL3932114W/Digital_signal_processing_in_communication_systems)). | FM uses `arg(x[n] * conj(x[n-1]))` scaled by sample rate and nominal deviation; CW adds a 700 Hz oscillator, and raw mode monitors I/Q as two audio channels. |
| [DSB carrier recovery](../../crates/dsp/src/lib.rs) | Costas-style suppressed-carrier phase recovery; J. P. Costas, [Synchronous Communications](https://doi.org/10.1109/JRPROC.1956.275063), *Proceedings of the IRE* 44(12), 1713–1718 (1956). | A bounded phase update from the squared rotated complex sample drives the DSB detector; this is a simplified digital loop. |
| [Channel filters and decimation](../../crates/dsp/src/filters.rs), [sideband filtering](../../crates/dsp/src/processing.rs) | Blackman-windowed sinc FIR design and complex modulation; S. W. Smith, [chapter 16: Windowed-Sinc Filters](https://www.dspguide.com/ch16.htm), with multirate background in Frerking. | Normalized taps, cascaded factor-two decimation and a translated complex FIR select the requested channel/sideband. Tap counts and cutoffs belong to this receiver. |
| [Audio filtering and resampling](../../crates/dsp/src/audio.rs), [one-pole filters](../../crates/dsp/src/processing.rs) | FIR anti-alias filtering, linear interpolation and single-pole recursive filters; Smith, [chapter 19: Recursive Filters](https://www.dspguide.com/ch19.htm), and Frerking's multirate background. | The output follows the destination audio rate; de-emphasis, optional audio cutoffs, envelope gain and clipping have receiver-specific settings. |
| [Spectrum](../../crates/dsp/src/spectrum.rs) | Hann-window spectral analysis; Smith, [chapter 9: Applications of the DFT](https://www.dspguide.com/ch9.htm). FFT execution uses [RustFFT](https://docs.rs/rustfft/6.4.1/rustfft/). | A 4096-bin FFT is shifted and normalized by the window sum, with magnitudes expressed in relative dBFS. The waterfall projects these bins; it does not imply calibrated RF power. |
| [FM stereo and de-emphasis](../../crates/dsp/src/audio.rs) | [ITU-R BS.450-4 (2019)](https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.450-4-201910-I!!PDF-E.pdf), sections 1.2 and 2.2: 50/75 µs emphasis, 19 kHz pilot, suppressed 38 kHz difference carrier and sum/difference matrix. | Pilot tracking, lock thresholds and stereo blend are local receiver choices; pilot failure falls back to mono. |

I/Q DC removal and covariance/gain correction, power/noise squelch, envelope gain, meters and impulse blanking are small receiver-specific control algorithms in [processing.rs](../../crates/dsp/src/processing.rs), [audio.rs](../../crates/dsp/src/audio.rs) and the receiver.
They use running moments, one-pole smoothing and bounded gains; no external complete enhancement system is claimed for them.
Non-FM impulse blanking substitutes the previous accepted complex sample when power exceeds the tracked threshold; it does not provide continuous-noise suppression.

## FM noise-reduction sources

| Source | Use and limits |
| --- | --- |
| ITU, [Handbook on Satellite Communications, third edition (2002)](https://www.itu.int/dms_pub/itu-r/opb/hdb/R-HDB-42-2002-PDF-E.pdf), section 4.1.3 | Physical background for FM discriminator/threshold noise, including an additional flat contribution. Guard-band fitting and its bounds are local adaptations, not a broadcast-music estimator supplied by this handbook. |
| T. Gerkmann and R. C. Hendriks, [Unbiased MMSE-Based Noise Power Estimation With Low Complexity and Low Tracking Delay](https://doi.org/10.1109/TASL.2011.2180896), *IEEE TASLP* 20(4), 1383–1393 (2012); [author manuscript](https://sps.ewi.tudelft.nl/pubs/gerkmann_unbiasedMMSE_TASL2012.pdf) | Equations 18 and 22–24 supply soft signal-presence probability and noise-power tracking in the long mono path. FM reference-band priors, bounds and contamination guards are local. |
| Y. Ephraim and D. Malah, [Speech Enhancement Using a Minimum Mean-Square Error Log-Spectral Amplitude Estimator](https://doi.org/10.1109/TASSP.1985.1164550), *IEEE ASSP* 33(2), 443–445 (1985); [author manuscript](https://malah.net.technion.ac.il/files/2017/08/Ephraim_Speech_Enhancement_Minimum_ASSP85.pdf) | Decision-directed SNR and log-spectral amplitude reconstruction in the mono path. Gain floors, persistent-signal protection and FM/music integration are local. |
| I. A. McCowan and H. Bourlard, [Microphone Array Post-filter based on Noise Field Coherence](https://publications.idiap.ch/downloads/reports/2001/rr01-40.pdf), IDIAP report 01-40, revised December 2002; journal version in *IEEE Speech and Audio Processing* 11(6), 709–716 (2003) | Reviews Zelinski auto/cross-spectral estimation and Wiener postfiltering. The stereo protector adapts that principle to redundant pilot-aligned FM sidebands, assuming approximately uncorrelated sideband noise. |
| M. Azarpour and G. Enzner, [Binaural noise reduction via cue-preserving MMSE filter and adaptive-blocking-based noise PSD estimation](https://doi.org/10.1186/s13634-017-0485-9), *EURASIP J. Adv. Signal Process.* 2017:49 | Background on spatial-cue preservation and common gains, not an implementation of the paper's full binaural system. |
| C. Breithaupt, T. Gerkmann and R. Martin, [Cepstral smoothing of spectral filter gains for speech enhancement without musical noise](https://uol.de/f/6/dept/mediphysik/ag/speech/download/paper/breithaupt_gerkmann_martin_cepstralSmoothing_spl2007.pdf), *IEEE Signal Processing Letters* (2007) | Background on short-lived spectral outliers and musical noise. kanade uses temporal power/gain smoothing; it does not implement the paper's cepstral smoother. |

The speech and microphone-array studies do not establish transparent recovery of broadcast music or arbitrary weak stereo content.
[Verification](verification.md) describes known-program checks, captured-I/Q comparisons and listening limits.

## Mode-specific reduction

The mode-dispatched noise-reduction filter separates complex-input processing from FM multiplex processing.
WFM uses delay-aligned long mono and short stereo estimators, NFM uses its narrowband discriminator estimator, and AM/DSB/USB/LSB/CW/RAW use input impulse blanking.
Impulse blanking is not continuous-noise suppression for those non-FM modes.
Native recording and browser Wasm use this same filter selection.

### WFM reference bands and mono estimation

The multiplex estimator measures out-of-band noise slope and bounded excess power in the 20.5–22 kHz guard band.
An additional flat component is motivated by FM threshold-noise behavior, with guard-band fitting and contamination limits specific to kanade.
References at 25–33 and 43–51 kHz can corroborate a lower flat floor.
The suppressed 38 kHz difference carrier has a fixed nominal frequency, but an absent/unusable pilot does not establish that its sidebands are empty.
Mirrored complex products detect DSB structure without pilot phase, and excess power rejects occupied reference bands.
These observations cannot recover stereo carrier phase or prove the absence of every auxiliary service.

The long mono path combines Gerkmann–Hendriks soft signal-presence/MMSE noise-power tracking with the FM reference priors and bounded noise learning.
Ephraim–Malah decision-directed log-spectral amplitude reconstruction supplies per-bin gains.
A bounded amplitude floor, persistent-signal protection and distortion-weighted Wiener target limit suppression of sustained quiet harmonics.
Power/gain smoothing, fast downward caps and overlap-add reconstruction limit abrupt noise openings and post-program tails.
A local maximum and triangular average over a 150 Hz radius form an upper gain envelope, blended halfway with the protected target to soften narrow spectral features.
Decision-directed history retains each bin's analytic estimate rather than feeding neighboring protection back into noise learning.
This regularization is a kanade adaptation; it is not the cited cepstral smoother or an added reverberator.

### WFM stereo protection

The short stereo estimator retains independent-bin attenuation, with pilot-aligned sum/difference protection that can relax suppression without exceeding unity gain or synthesizing stereo content.
A sum-to-sideband cross spectrum protects shared program structure, with matched temporal normalization and current-signal evidence to reject stale correlation.
A second protector adapts Zelinski-style auto/cross-spectral estimation and a distortion-weighted Wiener gain to the two redundant difference sidebands.
It can recognize wanted difference content that is independent of the sum channel, under an approximately uncorrelated-sideband-noise model.
Signed cross spectra are averaged across time and neighboring bins, and current cross evidence corroborates the slower estimate.
Broad, noise-qualified evidence permits stronger diffuse-content protection than sparse evidence.
These assumptions can fail under interference; side energy or a lower noise meter alone does not establish natural stereo reproduction.

### Integration and limits

WFM's long and short paths run while NR is enabled and are aligned before a raw-pilot-guided blend.
The long path uses 4096 samples, the short path 512 samples, both with 75% overlap.
NFM retains the short window without FM-broadcast pilot assumptions.
Raw pilot validity is delayed to match the processed samples and guards output decoding, so denoising cannot manufacture source synchronization.
Squelch, de-emphasis and output policy retain separate owners.
All filter/observation buffers are bounded, allocated at receiver construction and reset on reconfiguration.

Noise reduction trades residual noise against wanted-signal detail.
Weak independent stereo information, impulsive interference and program naturalness require the known-program and matched-listening checks in [verification](verification.md#dsp-comparisons).
The cited speech and microphone-array evaluations are background, not proof of transparent broadcast-music recovery.

## Audio policy and available observations

WFM has one demodulator with an independent `AudioMode`: Auto, Mono or Force Stereo.
Mono retains raw pilot/sideband observations even though it outputs the sum channel.
The decoder requires the delayed raw pilot and its own tracker to agree on synchronization.
Auto scales the difference contribution with a bounded receiver-quality score, Force Stereo requests unity while synchronized, and Mono requests zero; changes are smoothed.
Both stereo policies fall back to mono without synchronization.
The quality score is not a calibrated statistical probability, and missing lock does not establish that the transmitter sends mono.

The shared typed `SignalObservations` context distinguishes unavailable evidence (`None`) from a measured low-confidence result.

| Producer | Evidence | Use and limits |
| --- | --- | --- |
| WFM raw multiplex tracker | Pilot amplitude, phase error, confidence and lock | NR path selection/alignment and source-lock validation, regardless of output mode |
| WFM long-window spectrum | Mirrored sideband powers and cross-power coherence around 38 kHz, tagged as FM multiplex | Reject occupied noise-reference bands without claiming carrier phase recovery |
| Non-FM channel I/Q with NR enabled | Input power and mirrored band powers/coherence tagged as RF baseband | Input power drives impulse blanking; RF sidebands are not interpreted as an FM pilot, AM-stereo detector or a new continuous-noise estimator |
| NFM discriminator | Input power and narrowband noise spectrum | Narrowband estimation without FM-broadcast pilot/sideband assumptions |

## Parameters and maintenance

[Named NR parameters](../../crates/dsp/src/nr_parameters.rs) distinguish mathematical factors, published priors and empirical receiver tuning.
FFT sizes, reference bands, floors, tracking times, confidence gates and distortion weights are implementation choices unless their source is identified.
Preserve method attribution and describe adaptations when changing them.
Run wanted-program retention, noise, stereo phase and artifact regressions; compare the same captured input with processing delays aligned.
Record dated measurements and listening trials in task history, keeping this document focused on the implemented methods and their limits.
