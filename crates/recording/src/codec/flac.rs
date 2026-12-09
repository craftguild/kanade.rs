use crate::{Error, Result};
use flacenc::{
    bitsink::ByteSink,
    component::{BitRepr, StreamInfo},
    config,
    error::{Verified, Verify},
    source::{Context, Fill, FrameBuf},
};
use std::{
    fs::{File, OpenOptions},
    io::{Seek, SeekFrom, Write},
    path::Path,
};
/// Writes one frame at a time, retaining at most one 4096-frame PCM block.
pub struct Flac {
    file: File,
    config: Verified<config::Encoder>,
    info: StreamInfo,
    context: Context,
    pending: Vec<i32>,
    number: usize,
}
impl Flac {
    pub fn open(path: &Path, level: u8) -> Result<Self> {
        let mut config = config::Encoder::default();
        config.block_size = 4096;
        config.subframe_coding.use_lpc = level > 0;
        config.subframe_coding.fixed.max_order = (level as usize).min(4);
        config.subframe_coding.qlpc.lpc_order = [4, 4, 6, 6, 8, 10, 12, 16, 24][level as usize];
        let config = config.into_verified().map_err(super::error)?;
        let mut info = StreamInfo::new(48_000, 2, 16).map_err(super::error)?;
        info.set_block_sizes(4096, 4096).map_err(super::error)?;
        let file = OpenOptions::new().write(true).create_new(true).open(path)?;
        let mut writer = Self {
            file,
            config,
            info,
            context: Context::new(16, 2),
            pending: Vec::with_capacity(8192),
            number: 0,
        };
        writer.header()?;
        Ok(writer)
    }
    fn header(&mut self) -> Result<()> {
        let mut sink = ByteSink::new();
        self.info.write(&mut sink).map_err(super::error)?;
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(b"fLaC\x80\x00\x00\x22")?;
        self.file.write_all(sink.as_slice())?;
        Ok(())
    }
    fn frame(&mut self) -> Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let mut frame = FrameBuf::with_size(2, 4096).map_err(super::error)?;
        frame
            .fill_interleaved(&self.pending)
            .map_err(super::error)?;
        self.context
            .fill_interleaved(&self.pending)
            .map_err(super::error)?;
        let encoded =
            flacenc::encode_fixed_size_frame(&self.config, &frame, self.number, &self.info)
                .map_err(super::error)?;
        self.info.update_frame_info(&encoded);
        let mut sink = ByteSink::new();
        encoded.write(&mut sink).map_err(super::error)?;
        self.file.write_all(sink.as_slice())?;
        self.pending.clear();
        self.number += 1;
        Ok(())
    }
    pub fn write(&mut self, pcm: &[i16]) -> Result<()> {
        for sample in pcm {
            self.pending.push(*sample as i32);
            if self.pending.len() == 8192 {
                self.frame()?;
            }
        }
        Ok(())
    }
    pub fn finish(mut self) -> Result<()> {
        self.frame()?;
        if self.context.total_samples() > ((1usize << 36) - 1) {
            return Err(Error(
                "FLAC recording exceeds the sample-count limit".into(),
            ));
        }
        self.info
            .set_block_sizes(4096, 4096)
            .map_err(super::error)?;
        self.info.set_total_samples(self.context.total_samples());
        self.info.set_md5_digest(&self.context.md5_digest());
        self.header()?;
        self.file.sync_all()?;
        Ok(())
    }
}
