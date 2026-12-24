use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum RecordingFormat {
    #[serde(alias = "wav")]
    Wav,
    #[serde(alias = "flac")]
    Flac,
    #[serde(alias = "mp3")]
    Mp3,
    #[serde(alias = "iq")]
    Iq,
}
impl RecordingFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Mp3 => "mp3",
            Self::Iq => "sigmf",
        }
    }
}
impl std::fmt::Display for RecordingFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
