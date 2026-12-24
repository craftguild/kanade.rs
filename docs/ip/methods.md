# Implemented NR methods

The portable Rust receiver uses the following methods for audio demodulation and stereo difference processing.
Browser Wasm playback and native recording share the same implementations.

| Method | Source | Implementation |
| --- | --- | --- |
| Windowed spectral processing | S. W. Smith, [DFT applications](https://www.dspguide.com/ch9.htm) and [windowed FIR filters](https://www.dspguide.com/ch16.htm) | `nr-spectral` uses bounded square-root Hann STFT, 75% overlap and overlap-add reconstruction. |
| FM noise response | ITU, [Handbook on Satellite Communications](https://www.itu.int/dms_pub/itu-r/opb/hdb/R-HDB-42-2002-PDF-E.pdf), section 4.1.3 | `nr-fm-physics` uses the discrete response `4 sin²(pi f / fs)` with receiver-specific reference bands and a bounded flat component. |
| Minimum-statistics noise prior | Martin, [2001 paper](https://www.iks.rwth-aachen.de/fileadmin/publications/martin01c.pdf) | `nr-spp` uses finite-window minima inspired by minimum statistics. Fixed smoothing, bias factor, bootstrap and local tonal protection are receiver adaptations rather than the paper's optimal estimator. |
| Soft signal-presence noise tracking | Gerkmann and Hendriks, [2012 paper](https://doi.org/10.1109/TASL.2011.2180896), equations 18 and 22–24 | `nr-spp` implements linear-power, per-bin SPP/MMSE noise tracking; FM priors and learning bounds are receiver adaptations. |
| Log-spectral amplitude estimation | Ephraim and Malah, [1985 paper](https://doi.org/10.1109/TASSP.1985.1164550), equations 20–22 | `nr-log-mmse` implements analytic gain and a decision-directed prior, with local floors, preservation weights and gain-envelope regularization. The receiver applies it to the main audio and independently to the demodulated C-QUAM difference. |
| Auto/cross-spectral signal evidence | McCowan and Bourlard, [IDIAP report 01-40](https://publications.idiap.ch/downloads/reports/2001/rr01-40.pdf), revised 2002, journal version 2003 | `nr-cross-spectrum` applies auto/cross-spectral estimation to received redundant FM sidebands, with local confidence and preservation weights. The model assumes approximately uncorrelated sideband noise. |
| Quadrature noise observation | [US6738610B1](https://patents.google.com/patent/US6738610B1/en) | `us6738610b1` implements pilot-synchronous quadrature mixing, restricted-band filtering, squaring and averaging. Google Patents lists the publication as **Expired - Fee Related**. |
| Input impulse substitution | Receiver-specific running-power threshold | `nr-impulse` substitutes the previous accepted complex sample for detected impulses and rebases after a sustained level rise. |

## Receiver integration

Each `nr-core` pipeline stage receives an immutable original-I/Q span, the active signal and explicit sample-clock metadata.
WFM stereo restoration uses delayed audio and quadrature references after resampling, before the common main-audio pipeline.
Noise and signal-presence observations are separate from Audio mode and pilot-lock decisions.
Unusable quadrature observations carry an availability status rather than a measured zero-noise value.
The quadrature detector uses matched 5 kHz lowpass paths and a fixed 60 ms averaging time; zero-lag and fixed-lag evidence qualify coherent leakage.
The FM model converts its qualified quadrature variance to the current FFT window's power units.
Occupied supplementary bands retain the last qualified flat prior.
Noise tracking rebases to a newly available independent reference's measured power scale.
Gain floors, temporal smoothing, weak-program protection and gain-envelope regularization are receiver-specific adaptations.
