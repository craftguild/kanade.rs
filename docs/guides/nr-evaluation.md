# NR evaluation

`kanade-nr-eval` creates synthetic receiver inputs and measures externally processed audio.
The executable uses the shared Rust receiver DSP for its NR OFF references.
Use `generate` to create a reference or listening WAV and `test` to score processed audio.

## Build

```sh
make build ARTIFACT=nr-eval
```

The build prints the executable location.
Use `kanade-nr-eval generate --help` or `kanade-nr-eval test --help` for the command options.

## Generate a reference

```sh
kanade-nr-eval generate \
  --input music.flac --output fixed.sigmf \
  --mode wfm --channels stereo \
  --noise-mode specified --rf-snr-db 20
```

Input is mono or stereo WAV/FLAC.
`--start` selects the source start in seconds, `--duration` selects its length, and `--padding` adds known silence at both ends.
Their defaults are 0, 10 and 1 second respectively.
Generation reports source decoding, RF synthesis, I/Q rendering and output writing on stderr.
On a terminal, rendering shows an I/Q-frame progress bar with elapsed time and an estimated remaining time; other phases use a spinner.
Redirected stderr contains one plain log line per phase, while stdout retains the final output summary.
The selected interval must exist in the source.
The generator converts audio to 48 kHz and applies modulation-specific band limiting and a common transmit gain.
The original selected PCM, including channel conversion and padding, is retained separately.

`--mode` accepts `wfm`, `nfm`, `am`, `dsb`, `usb` and `lsb`.
`--channels auto` selects stereo for two-channel WFM input and mono otherwise.
`--channels mono --mono-source mix|left|right` converts stereo before modulation and noise addition; `mix` is `(L+R)/2`.
Explicit stereo requires WFM or AM and a pilot.
`--mode am --channels stereo` produces C-QUAM.

| Option | Default |
| --- | --- |
| `--iq-rate` | 2400000 samples/s |
| `--bandwidth-hz` | WFM 200000; NFM 12500; AM 9000; DSB 6000; USB/LSB 2400 |
| `--deviation-hz` | WFM 75000; NFM 2500 |
| `--emphasis-us` | WFM 50; NFM 0; selectable values 0, 50, 75 |
| `--pilot` | `auto`: on for stereo WFM/AM, off for mono |
| `--am-depth` | 0.8 |
| `--seed` | 1 |

The generated RF center is 0 Hz and the selected carrier is offset by 180000 Hz.
The offset and receive-band edges are recorded in the metadata.
The common receiver configuration used for the references is returned by `GenerateOptions::receiver`; it disables NR, squelch and synthetic I/Q correction and uses 48 kHz audio.

### Noise level and variation

`--rf-snr-db` specifies the ratio of receive-band RF signal power to added noise power, rather than the demodulated audio S/N.
Smaller values mean stronger noise.
`specified` uses a fixed value, defaulting to 20 dB.
The signal-power calibration uses the selected source interval's average receive-band power and does not follow instantaneous audio amplitude, so noise remains during silence.

```sh
kanade-nr-eval generate \
  --input music.wav --output varying.sigmf \
  --noise-mode range --rf-snr-range 10:30 \
  --variation continuous --interval 2 --seed 1
```

`range` requires a numeric `MIN:MAX` pair.
It draws irregular targets uniformly in dB, at the interval specified by `--interval` (default 2 seconds).
`step` holds each target until the next update; `continuous` interpolates between targets using `3u²−2u³`.
The source plays continuously without resetting the receiver at target changes.
Padding uses the schedule's boundary values.
The target sequence and Gaussian-noise sequence use separate SplitMix64 streams derived from the supplied seed; Gaussian samples use Box–Muller generation.
Reproduction uses the recorded algorithm version, source, conditions and seed with the same generator build.
Random targets do not necessarily visit the range endpoints.

The noise model is receive-band additive Gaussian noise with a time-varying envelope.
Optional propagation models apply before noise addition.
The generator does not model interfering stations or qualify physical hardware.
RF measurements are recorded before I/Q quantization, together with the common I/Q headroom gain, quantization error and clipped-component count.
The RF working rates are 300 kHz for WFM and 48 kHz for the narrow modes; I/Q is sinc-interpolated to the requested capture rate.
Generation memory grows with the selected interval and working rate.

### SigMF contents

Each output is one uncompressed `.sigmf` tar archive containing standard [SigMF](https://sigmf.org/index.html#sigmf-file-types) recordings and an `evaluation.json` manifest.
It contains the noisy `cu8` I/Q, original `rf32_le` PCM, clean NR OFF reference PCM and noisy NR OFF baseline PCM.
The collection links their metadata hashes, and each recording includes its data hash, rate, channel count and length.
Evaluation metadata records the active interval, modulation, conversion, gains, seed, target control points, measured RF windows and quantization statistics.
Existing output files are preserved; a completed archive is published from a temporary file.

### Propagation models

Five independent comparison models operate on complex baseband I/Q for all six modulation modes.
They approximate propagation effects without terrain, transmitter coordinates or receiver coordinates.
Enable a model with its bare flag; all models are disabled by default, and detailed options require their model flag.
Coherent addition can produce cancellation and amplitude variation naturally.

| Enable flag | Detailed suffixes and defaults |
| --- | --- |
| `--multipath-reflection` | `delay-us=5.0`, `level-db=-6.0`, `phase-deg=90.0`, `doppler-hz=2.0` |
| `--multipath-diffraction` | `fresnel-v=1.0`, `variation-v=0.5`, `interval=2.0` |
| `--multipath-scattering` | `paths=8`, `level-db=-10.0`, `delay-spread-us=2.0`, `doppler-hz=3.0` |
| `--multipath-refraction` | `delay-us=5.0`, `variation-us=0.05`, `interval=2.0`, `carrier-hz=100000000` |
| `--multipath-shadowing` | `loss-db=12.0`, `variation-db=4.0`, `interval=2.0` |

Append a suffix to its enable flag, for example `--multipath-reflection-delay-us 10`.
Delays and delay spreads use microseconds; intervals use seconds.
Relative levels express power ratios in dB, with amplitude gain `10^(dB/20)`; the scattering level is the total mean power assigned to its extra paths.
The scattering Doppler value is a nonnegative maximum, while reflection accepts a signed relative shift.
Variation values are half-ranges around their centers; zero variation or Doppler selects static behavior.

```sh
kanade-nr-eval generate \
  --input music.flac --output propagation.wav --format wav \
  --rf-snr-db 15 \
  --multipath-reflection --multipath-reflection-level-db -3 \
  --multipath-shadowing --seed 1
```

Models run in the fixed order reflection, diffraction, scattering, refraction and shadowing, independent of argument order.
Each stage processes the preceding stage's output.
The timeline starts at the first output I/Q sample and continues through padding without resetting the receiver.
Different models use independent random streams derived from `--seed`, separate from target-noise and Gaussian-noise streams.
Diffraction, refraction and shadowing draw uniform targets within their ranges and connect them with smoothstep interpolation.

Reflection adds one delayed, phase-rotated copy with constant relative Doppler.
Diffraction applies the single knife-edge excess-loss approximation from [ITU-R P.526-15 §4.1](https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.526-15-201910-S!!PDF-E.pdf), with zero excess loss at `v <= -0.78`.
Scattering adds a finite set of delayed copies with seeded uniform delays, initial phases and arrival angles; path Doppler is the maximum shift multiplied by the cosine of its arrival angle.
Mean scattered power is divided equally among paths without instantaneous normalization.
The finite-path model follows the [delayed complex-gain channel representation](https://www.mathworks.com/help/comm/ug/fading-channels.html).

Refraction models a single varying delay `tau(t)` and multiplies delayed I/Q by `exp(-j*2*pi*fc*(tau(t)-tau(0)))`.
Its nominal RF carrier `fc` is independent of the capture's 180000 Hz digital offset and can be adjusted for the intended band.
An isolated refracted path may have little audible effect, depending on the modulation.
Shadowing applies `10^(-loss_db(t)/20)` attenuation using the configured bounded loss range.
Fractional delays use windowed-sinc interpolation, integral delays copy exact samples, and samples beyond the input are zero.
The output length is unchanged.

All numeric values must be finite.
Delays and delay spreads are within 0–1000 microseconds, scattering has 1–32 paths, relative levels are within -120–120 dB, and the full shadow-loss range is within 0–120 dB.
The full diffraction parameter range is within -10000–10000, and the refraction carrier is within 1–10000000000 Hz.
Intervals must be positive, and varying curves allow at most one million control points.
Refraction's full delay range must remain nonnegative and within 1000 microseconds; its maximum delay slope must preserve forward time and keep induced Doppler below the working Nyquist frequency.

RF noise power is calibrated against the unimpaired signal before the propagation stages.
Fades do not reduce the noise level, and there is no instantaneous signal-strength normalization.
One common I/Q headroom factor covers the unimpaired reference, propagated signal and noisy output before cu8 quantization.
The primary clean PCM bypasses both propagation and added noise, so channel distortion and lost stereo information remain measurable errors.

Generated archives use evaluation schema v3 and retain the four SigMF recordings.
Propagation metadata records resolved options, stage order, seed, algorithm identity, working geometry and received RF-power windows measured in the receive band before quantization.
Each window contains propagated signal power, noise power and their ratio; a signal below the numerical floor has an explicit N/A reason.
The reader accepts schema v1 archives as propagation-disabled data and schema v1/v2 archives without stereo impairment.
The JSON report uses schema v3 and includes propagation and stereo-impairment metadata, with `null` for missing fields from older archives.
Noise-target time windows and S/N groups use pre-propagation calibration.
Received RF windows report power after the configured propagation effects.

### Listen to the generated noise conditions

```sh
kanade-nr-eval generate \
  --format wav --input music.flac --output listen.wav \
  --noise-mode range --rf-snr-range 10:30 \
  --variation continuous --interval 2 --seed 1
```

`--format wav` writes the noisy NR OFF receiver output as 48 kHz float WAV, including padding.
It accepts WAV/FLAC sources and uses the same modulation, mono conversion, noise and I/Q quantization as the SigMF baseline.
The output keeps the selected mono/stereo channel count and is published atomically without overwriting an existing file.
This mode renders the noisy stream without writing an I/Q recording or building a SigMF archive.
`--format sigmf` is the default and supplies the reference archive used by `test`.

## Stereo component impairment

Pilot-bearing stereo WFM and AM accept independent amplitude gains for difference information and the stereo identifier.
The generator applies these gains before modulation and adds propagation effects and receiver noise afterward.

| Option | Meaning and default |
| --- | --- |
| `--stereo-side-gain G` | Fixed difference amplitude ratio, `0..1`; default `1` |
| `--stereo-side-gain-range MIN:MAX` | Random difference amplitude targets in the inclusive `0..1` domain |
| `--stereo-pilot-gain G` | Fixed pilot amplitude ratio, `0..1`; default `1` |
| `--stereo-pilot-gain-range MIN:MAX` | Independent random pilot amplitude targets |
| `--stereo-variation continuous\|step` | Smoothstep interpolation or held targets; default `continuous` |
| `--stereo-interval SEC` | Positive target interval; default `2` seconds |

Fixed and range options for the same component conflict; equal bounds give a constant gain.
Variation and interval options require at least one gain option.
Both schedules start at I/Q time zero and include leading and trailing padding.
Independent SplitMix64 streams from `--seed` select targets uniformly in amplitude ratio without changing the noise or propagation streams.
WFM scales the difference sidebands and 19 kHz pilot while preserving the main multiplex component and pilot/carrier phase relationship.
C-QUAM scales difference information and the 25 Hz pilot in the phase-modulating term while preserving the sum envelope.
AM uses a nominal pilot amplitude of 5% before the specified pilot gain.

```sh
kanade-nr-eval generate --input music.flac --output reception.sigmf \
  --mode am --channels stereo \
  --stereo-side-gain-range 0.2:0.8 \
  --stereo-pilot-gain-range 0.05:1 \
  --stereo-variation continuous --stereo-interval 2 --seed 1
```

The same options with `--format wav` produce NR OFF listening audio by demodulating the impaired I/Q through the common receiver.
Difference attenuation reduces wanted stereo information without reducing subsequently added noise; pilot attenuation can also cause Auto reception to fall back to mono.
The original and clean recordings bypass component impairment, propagation and added noise, so stereo loss remains an evaluation error.
The schema v3 `stereo` metadata records the algorithm, seed, duration, gain configuration and actual time-zero-based control points; the reader checks them against the generation conditions.
Both gains default to unity when omitted.

## Evaluate processed audio

```sh
kanade-nr-eval test \
  --reference varying.sigmf --processed nr-output.wav \
  --output report.json --format text
```

The processed file is externally produced mono/stereo WAV or FLAC covering the generated signal's active interval.
It can be evaluated with any NR method; this command does not execute NR or select its settings.
The reader verifies the SigMF data, metadata, collection and declared geometry without extracting files.
`--output` saves the complete JSON report; `--format text|json` selects stdout presentation and defaults to `text`.

Audio is converted to 48 kHz without independent channel normalization.
Automatic alignment estimates one common delay for both channels within ±500 ms using reference correlation and fractional refinement.
The estimated delay and correlation are reported; `--delay-ms` supplies a known delay instead.
An unidentifiable correlation uses zero delay and explicitly records that limitation.
The processed audio must cover the aligned active interval.

The primary reference is the unimpaired NR OFF receiver output, preserving its demodulator, filter and emphasis response while bypassing both propagation and added noise.
A source component absent from the original M/D signal is excluded from the wanted reference, so quantization or pilot leakage cannot create wanted stereo content.

## Measurements

For `M=(L+R)/2` and `D=(L−R)/2`, a constant two-input linear projection separates coherent wanted transfer, M/D leakage and remaining error.
The reported gain is the coefficient magnitude; phase exposes polarity reversal.
The relative D/M gain is `|A_DD|/|A_MM|`.
Independent reference components are required to identify the two-input transfer; absent or collinear references produce an explicit N/A reason.
Frequency bands below the local reference-power floor also have undefined transfer measurements.

Reference SDR compares the processed samples directly with the reference, without rescaling the target to match attenuation.
The coherent signal/residual ratio is reported separately, together with absolute gains and residual RMS.
The residual includes noise and processing distortion; it is not a perceptual classification of every artificial sound.
This distinction addresses the scaling and reference-filter pitfalls discussed by [Le Roux et al., “SDR — Half-Baked or Well Done?”](https://arxiv.org/abs/1811.02508).

The report includes aggregate M/D measurements, band gains and phase, 500 ms time windows, and sample-weighted 5 dB RF S/N groups.
RF S/N groups use the recorded input schedule on the reference timeline.
It reports channel structure, complete mono collapse and coherent side-polarity reversal without assigning a subjective stereo-quality threshold or an overall rank.

Known quiet padding supports residual RMS, PSD and temporal power-variation diagnostics.
Quiet measurements use only padding covered by the processed file after alignment; missing padding is not counted as silence, and an uncovered post-program tail is N/A.
The local musical-noise proxy computes a raw fourth/second-moment ratio of spectral power per frequency bin, then compares processed and baseline statistics.
The per-bin pooling adapts the higher-order-statistics approach described by [Takahashi et al. (2010)](https://link.springer.com/article/10.1155/2010/431347).
The post-program residual from 20 to 200 ms is also reported separately from later quiet noise.
An artifact proxy does not identify every kind of pumping, reverberation change or audible artificial sound.
Missing quiet intervals, absent references and unbounded zero-error ratios are N/A with reasons, not zero-valued quality scores.

## Reference benchmark

The [README measurements](../../README.md#reference-measurements) use an eight-second stereo multitone at 48 kHz.
At sample `n`, set `t = n / 48000` and `s(f) = sin(2π f t)`.

```text
M = (0.16 s(431) + 0.08 s(1187) + 0.04 s(2723) + 0.02 s(7507)) × (0.72 + 0.28 s(1.3))
D = (0.10 s(733) + 0.05 s(1723) + 0.04 s(3217) + 0.025 s(11021)) × (0.70 + 0.30 sin(2π × 0.73 × t + 0.7))
L = M + D
R = M − D
```

Generate stereo I/Q at 2.4 MS/s with one second of padding at each end and seed 1.
Use the default receive bandwidths, pilot levels and modulation parameters for WFM and AM.
Set a fixed RF S/N of 25 dB for WFM and 20 dB for C-QUAM.
For the second WFM case, set 20 dB RF S/N before propagation and enable reflection with 3 µs delay, −8 dB relative power, 90° initial phase and 4 Hz relative Doppler.

For each archive, construct a `Receiver` from `GenerateOptions::receiver(2)`, enable NR, and replay its I/Q in Auto audio mode.
Evaluate the resulting PCM against the archive, using the NR delay reported by `Receiver::nr_status()`.
With NR enabled in Auto, the added delay is 77.65 ms for WFM and 48.64 ms for C-QUAM.
WFM Mono bypasses the 2048-sample stereo restoration window, leaving 34.99 ms of NR delay at these sample rates.
The evaluator scores the active eight seconds against the unimpaired NR-off decode, with the noisy NR-off decode of the same I/Q as the baseline.
The table uses `mid_sdr_improvement_db`, `side_sdr_improvement_db` and `20 log10((D/M on) / (D/M off))`, where each D/M is the reported `relative_side_gain`.

## Rust API

The crate exposes `generate::generate`, `generate::generate_audio`, `generate::generate_wav`, `evaluate::evaluate`, `evaluate::evaluate_audio`, `evaluate::compare_audio`, `propagation::apply`, and `archive::EvaluationArchive`.
`generate::generate_with_progress` and `generate::generate_wav_with_progress` accept a callback for `generate::Progress` phase and I/Q-frame events.
`GenerateOptions::propagation` holds optional typed settings for each model, with no models enabled by default.
`EvaluationArchive::reader("iq")` supplies the verified I/Q bytes to an external processing pipeline, and `audio("clean"|"baseline"|"original")` reads the reference PCM.
Library consumers can disable default features to omit the CLI presentation dependency and its prepared-binary requirement.
