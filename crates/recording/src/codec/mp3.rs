use crate::{Encoding, Error, Result};
use mp3lame_encoder::{Bitrate, Builder, Encoder, FlushGap, InterleavedPcm, Quality, VbrMode};
use std::{
    fs::{File, OpenOptions},
    io::{Seek, SeekFrom, Write},
    path::Path,
};
pub struct Mp3 {
    encoder: Encoder,
    file: File,
}
impl Mp3 {
    pub fn open(path: &Path, settings: &Encoding) -> Result<Self> {
        let mut builder =
            Builder::new().ok_or_else(|| Error("Cannot allocate MP3 encoder".into()))?;
        builder.set_num_channels(2).map_err(super::error)?;
        builder.set_sample_rate(48_000).map_err(super::error)?;
        builder
            .set_output_sample_rate(std::num::NonZeroU32::new(48_000))
            .map_err(super::error)?;
        let bitrate = match settings.bitrate {
            64 => Bitrate::Kbps64,
            96 => Bitrate::Kbps96,
            128 => Bitrate::Kbps128,
            160 => Bitrate::Kbps160,
            192 => Bitrate::Kbps192,
            256 => Bitrate::Kbps256,
            _ => Bitrate::Kbps320,
        };
        builder.set_brate(bitrate).map_err(super::error)?;
        builder
            .set_vbr_mode(match settings.bitrate_mode.as_str() {
                "abr" => VbrMode::Abr,
                "vbr" => VbrMode::Mtrh,
                _ => VbrMode::Off,
            })
            .map_err(super::error)?;
        let quality = match settings.quality {
            0 => Quality::Best,
            1 => Quality::SecondBest,
            2 => Quality::NearBest,
            3 => Quality::VeryNice,
            4 => Quality::Nice,
            5 => Quality::Good,
            6 => Quality::Decent,
            7 => Quality::Ok,
            8 => Quality::SecondWorst,
            _ => Quality::Worst,
        };
        builder.set_vbr_quality(quality).map_err(super::error)?;
        if settings.bitrate_mode == "abr" {
            set_abr(&mut builder, settings.bitrate)?;
        }
        let encoder = builder.build().map_err(super::error)?;
        let file = OpenOptions::new().write(true).create_new(true).open(path)?;
        Ok(Self { encoder, file })
    }
    pub fn write(&mut self, pcm: &[i16]) -> Result<()> {
        let mut data = Vec::with_capacity(pcm.len() * 2 + 7200);
        self.encoder
            .encode_to_vec(InterleavedPcm(pcm), &mut data)
            .map_err(super::error)?;
        self.file.write_all(&data)?;
        Ok(())
    }
    pub fn finish(mut self) -> Result<()> {
        let mut data = Vec::with_capacity(16_384);
        self.encoder
            .flush_to_vec::<FlushGap>(&mut data)
            .map_err(super::error)?;
        self.file.write_all(&data)?;
        let mut tag = Vec::with_capacity(self.encoder.lame_tag_size());
        if self.encoder.lame_tag_encode_to_vec(&mut tag).is_some() {
            self.file.seek(SeekFrom::Start(0))?;
            self.file.write_all(&tag)?;
        }
        self.file.sync_all()?;
        Ok(())
    }
}
fn set_abr(builder: &mut Builder, bitrate: u32) -> Result<()> {
    // SAFETY: Builder retains exclusive ownership of this live LAME handle. The setter
    // neither transfers ownership nor keeps a borrowed Rust pointer after returning.
    let status =
        unsafe { mp3lame_sys::lame_set_VBR_mean_bitrate_kbps(builder.as_ptr(), bitrate as i32) };
    if status < 0 {
        return Err(Error("Unsupported MP3 ABR bitrate".into()));
    }
    Ok(())
}
