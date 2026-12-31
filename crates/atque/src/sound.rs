//! Sounds: conversion between `snd ` resources and WAV files.
//!
//! The formats are described in `app/docs/content/en/design/resources.md`.

use crate::bytes::{array, size, slice};
use crate::{Error, Result};

const SND: &str = "sound data";
const DAMAGED: Error = Error::Invalid("not a valid WAV file");
/// Chunk of a WAV file with the original resource.
const ORIGINAL: &[u8; 4] = b"aqSN";
/// Offset of the sound header in new resources, after one data type and one
/// command.
const HEADER_OFFSET: usize = 20;
/// Size of the header that has more than one format.
const EXTENDED_HEADER_SIZE: usize = 64;

/// A sound without compression.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sound {
    /// Frames per second, as a 16.16 fixed point number.
    rate: u32,
    is_stereo: bool,
    /// Whether the samples have 16 bits, signed and big-endian. Others have 8
    /// bits and are unsigned.
    is_wide: bool,
    samples: Vec<u8>,
}

impl Sound {
    /// Returns the frames per second as a whole number, as in a WAV file.
    fn whole_rate(&self) -> u32 {
        self.rate.saturating_add(0x8000) >> 16
    }

    fn frame_size(&self) -> usize {
        (1 + usize::from(self.is_wide)) * (1 + usize::from(self.is_stereo))
    }

    fn from_resource(resource: &[u8]) -> Result<Self> {
        let u16_at = |at| array(resource, at, SND).map(u16::from_be_bytes);
        let commands = match u16_at(0)? {
            1 => 4 + 6 * usize::from(u16_at(2)?),
            2 => 4,
            _ => return Err(Error::Invalid("unknown format of a sound")),
        };
        let mut header = None;
        for index in 0..usize::from(u16_at(commands)?) {
            let command = commands + 2 + 8 * index;
            if u16_at(command)? == 0x8051 {
                header = Some(size(resource, command + 4, SND)?);
                break;
            }
        }
        let header = header.ok_or(Error::Unsupported("sounds without samples"))?;
        let header = resource.get(header..).ok_or(Error::OutOfBounds(SND))?;
        let u32_at = |at| array(header, at, SND).map(u32::from_be_bytes);
        if u32_at(0)? != 0 {
            return Err(Error::Unsupported("sounds with samples elsewhere"));
        }
        let mut sound = Self {
            rate: u32_at(8)?,
            is_stereo: false,
            is_wide: false,
            samples: Vec::new(),
        };
        let kind = slice(header, 20, 1, SND)?[0];
        if kind == 0 {
            sound.samples = slice(header, 22, size(header, 4, SND)?, SND)?.to_vec();
            return Ok(sound);
        }
        sound.is_stereo = match u32_at(4)? {
            1 => false,
            2 => true,
            _ => return Err(Error::Unsupported("sounds with more than two channels")),
        };
        let depth = match kind {
            0xFF => 48,
            0xFE => {
                if u32_at(40)?.to_be_bytes() != *b"twos" || array(header, 56, SND)? != [0xFF; 2] {
                    return Err(Error::Unsupported("compressed sounds"));
                }
                62
            }
            _ => return Err(Error::Invalid("unknown header of a sound")),
        };
        sound.is_wide = match u16::from_be_bytes(array(header, depth, SND)?) {
            8 => false,
            16 => true,
            _ => return Err(Error::Unsupported("sounds with this sample size")),
        };
        let length = size(header, 22, SND)?
            .checked_mul(sound.frame_size())
            .ok_or(Error::OutOfBounds(SND))?;
        sound.samples = slice(header, EXTENDED_HEADER_SIZE, length, SND)?.to_vec();
        if kind == 0xFE && !sound.is_wide {
            sound.samples.iter_mut().for_each(|value| *value ^= 0x80);
        }
        Ok(sound)
    }

    fn to_resource(&self) -> Result<Vec<u8>> {
        let frames = i32::try_from(self.samples.len() / self.frame_size())
            .map_err(|_| Error::TooLarge("length of the sound"))?;
        // Format 1 with one data type: samples, and the number of channels.
        let mut data = vec![0, 1, 0, 1, 0, 5, 0, 0, 0];
        data.push(if self.is_stereo { 0xC0 } else { 0x80 });
        data.extend([0, 1, 0x80, 0x51, 0, 0]);
        data.extend((HEADER_OFFSET as u32).to_be_bytes());

        data.extend([0; 4]);
        data.extend((1 + u32::from(self.is_stereo)).to_be_bytes());
        data.extend(self.rate.to_be_bytes());
        // No loop.
        data.extend([0; 8]);
        data.extend([0xFF, 0]);
        data.extend(frames.to_be_bytes());
        data.extend([0; 22]);
        data.extend([0, if self.is_wide { 16 } else { 8 }]);
        data.resize(HEADER_OFFSET + EXTENDED_HEADER_SIZE, 0);
        data.extend(&self.samples);
        Ok(data)
    }

    /// Writes a WAV file, which can also keep the original resource.
    fn to_wav(&self, original: Option<&[u8]>) -> Result<Vec<u8>> {
        let frame = self.frame_size() as u32;
        let rate = self.whole_rate();
        let mut format = vec![1, 0, 1 + u8::from(self.is_stereo), 0];
        format.extend(rate.to_le_bytes());
        format.extend((rate * frame).to_le_bytes());
        format.extend([frame as u8, 0, if self.is_wide { 16 } else { 8 }, 0]);
        let mut samples = self.samples.clone();
        if self.is_wide {
            samples
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .for_each(|v| v.reverse());
        }

        let mut content = b"WAVE".to_vec();
        let mut add = |name: &[u8; 4], data: &[u8]| {
            content.extend(name);
            content.extend((data.len() as u32).to_le_bytes());
            content.extend(data);
            content.resize(content.len().next_multiple_of(2), 0);
        };
        add(b"fmt ", &format);
        add(b"data", &samples);
        if let Some(original) = original {
            add(ORIGINAL, original);
        }
        let size =
            u32::try_from(content.len()).map_err(|_| Error::TooLarge("length of the sound"))?;
        Ok([b"RIFF", &size.to_le_bytes(), &content[..]].concat())
    }

    /// Reads a WAV file, and the original resource if the file has it.
    fn from_wav(file: &[u8]) -> Result<(Self, Option<&[u8]>)> {
        if file.get(..4) != Some(b"RIFF") || file.get(8..12) != Some(b"WAVE") {
            return Err(DAMAGED);
        }
        let (mut format, mut data, mut original) = (None, None, None);
        let mut rest = &file[12..];
        while let Some((name, after)) = rest.split_first_chunk::<4>()
            && let Some((length, after)) = after.split_first_chunk::<4>()
        {
            let length = u32::from_le_bytes(*length) as usize;
            // Some programs write a wrong size in the last chunk.
            let content = &after[..length.min(after.len())];
            match name {
                b"fmt " => format = Some(content),
                b"data" => data = data.or(Some(content)),
                ORIGINAL => original = Some(content),
                _ => {}
            }
            rest = after.get(length.next_multiple_of(2)..).unwrap_or_default();
        }
        let (format, data) = (format.ok_or(DAMAGED)?, data.ok_or(DAMAGED)?);
        let u16_at = |at| array(format, at, "format of the sound").map(u16::from_le_bytes);
        let is_stereo = match u16_at(2)? {
            1 => false,
            2 => true,
            _ => return Err(Error::Unsupported("sounds with more than two channels")),
        };
        let rate = u32::from_le_bytes(array(format, 4, "format of the sound")?);
        let rate = u16::try_from(rate).map_err(|_| Error::TooLarge("sample rate of the sound"))?;
        // The extensible format has the real one in another field.
        let kind = match u16_at(0)? {
            0xFFFE => u16_at(24)?,
            kind => kind,
        };
        let depth = u16_at(14)?;
        // The highest two bytes of longer samples, which are little-endian.
        let high = |size: usize| -> Vec<u8> {
            let samples = data.chunks_exact(size);
            samples.flat_map(|v| [v[size - 1], v[size - 2]]).collect()
        };
        let mut samples = match (kind, depth) {
            (1, 8) => data.to_vec(),
            (1, 16 | 24 | 32) => high(usize::from(depth / 8)),
            (3, 32) => data
                .as_chunks()
                .0
                .iter()
                .flat_map(|&value| {
                    let value = f32::from_le_bytes(value) * 32768.0;
                    // The conversion stays in the range of the type.
                    (value.round() as i16).to_be_bytes()
                })
                .collect(),
            _ => return Err(Error::Unsupported("compressed WAV files")),
        };
        let mut sound = Self {
            rate: u32::from(rate) << 16,
            is_stereo,
            is_wide: depth != 8,
            samples: Vec::new(),
        };
        samples.truncate(samples.len() / sound.frame_size() * sound.frame_size());
        sound.samples = samples;
        Ok((sound, original))
    }
}

/// Converts a `snd ` resource to a WAV file.
///
/// The file also keeps the resource if [`from_wav`] could not make the same one.
///
/// # Errors
///
/// Fails if the sound is damaged or compressed.
pub(crate) fn to_wav(resource: &[u8]) -> Result<Vec<u8>> {
    let sound = Sound::from_resource(resource)?;
    let file = sound.to_wav(None)?;
    if from_wav(&file)? == resource {
        return Ok(file);
    }
    sound.to_wav(Some(resource))
}

/// Converts a WAV file to a `snd ` resource.
///
/// If the file still has the resource that it was made from, and sounds the
/// same, that resource is used.
///
/// # Errors
///
/// Fails if the file is damaged, or has a format that the games cannot play.
pub(crate) fn from_wav(file: &[u8]) -> Result<Vec<u8>> {
    let (mut sound, original) = Sound::from_wav(file)?;
    if let Some(resource) = original
        && let Ok(original) = Sound::from_resource(resource)
        && original.whole_rate() == sound.whole_rate()
    {
        // A WAV file cannot have a fraction.
        sound.rate = original.rate;
        if original == sound {
            return Ok(resource.to_vec());
        }
    }
    sound.to_resource()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(is_stereo: bool, is_wide: bool) -> Sound {
        Sound {
            rate: 22050 << 16,
            is_stereo,
            is_wide,
            samples: (0..12).map(|i| i * 21).collect(),
        }
    }

    /// Writes a WAV file with one second of a format.
    fn wav(kind: u16, channels: u16, depth: u16, data: &[u8]) -> Vec<u8> {
        let mut file = sound(false, false).to_wav(None).unwrap();
        file.truncate(44);
        file[20..22].copy_from_slice(&kind.to_le_bytes());
        file[22..24].copy_from_slice(&channels.to_le_bytes());
        file[34..36].copy_from_slice(&depth.to_le_bytes());
        file[40..44].copy_from_slice(&(data.len() as u32).to_le_bytes());
        file.extend(data);
        file
    }

    #[test]
    fn sounds_survive_conversion() {
        for (is_stereo, is_wide) in [(false, false), (false, true), (true, false), (true, true)] {
            let sound = sound(is_stereo, is_wide);
            let resource = sound.to_resource().unwrap();
            assert_eq!(Sound::from_resource(&resource).unwrap(), sound);
            let file = to_wav(&resource).unwrap();
            assert_eq!(file.len(), 44 + 12, "no original is needed");
            assert_eq!(from_wav(&file).unwrap(), resource);
        }
        let file = to_wav(&sound(false, true).to_resource().unwrap()).unwrap();
        assert_eq!(file[44..48], [21, 0, 63, 42], "little-endian");
    }

    #[test]
    fn other_resources_keep_their_bytes() {
        // Format 2 with a standard header, and a rate with a fraction.
        let mut resource = vec![0, 2, 0, 0, 0, 1, 0x80, 0x51, 0, 0, 0, 0, 0, 14];
        resource.extend([0, 0, 0, 0, 0, 0, 0, 3, 0x56, 0xEE, 0x8B, 0xA3]);
        resource.extend([0, 0, 0, 1, 0, 0, 0, 2, 0, 60, 7, 8, 9]);
        let mut file = to_wav(&resource).unwrap();
        assert_eq!(from_wav(&file).unwrap(), resource);
        // An edited sound keeps the exact rate.
        file[44] = 99;
        let edited = Sound::from_resource(&from_wav(&file).unwrap()).unwrap();
        assert_eq!(
            (edited.rate, &edited.samples[..]),
            (0x56EE_8BA3, &[99, 8, 9][..])
        );

        // Signed samples of 8 bits.
        let mut twos = sound(false, false).to_resource().unwrap();
        twos[40] = 0xFE;
        twos[60..64].copy_from_slice(b"twos");
        twos[76..78].fill(0xFF);
        twos[68..70].fill(0);
        twos[83] = 8;
        let file = to_wav(&twos).unwrap();
        assert_eq!(file[44..46], [0x80, 0x80 + 21]);
        assert_eq!(from_wav(&file).unwrap(), twos);
    }

    #[test]
    fn files_of_editors_are_read() {
        let samples = |file: &[u8]| Sound::from_wav(file).map(|(sound, _)| sound.samples);
        assert_eq!(samples(&wav(1, 1, 24, &[1, 2, 3])), Ok(vec![3, 2]));
        let mut floats = 0.5_f32.to_le_bytes().to_vec();
        floats.extend(2_f32.to_le_bytes());
        assert_eq!(
            samples(&wav(3, 1, 32, &floats)),
            Ok(vec![0x40, 0, 0x7F, 0xFF])
        );
        // Half of a frame at the end is dropped.
        assert_eq!(samples(&wav(1, 2, 8, &[1, 2, 3])), Ok(vec![1, 2]));

        assert!(samples(&wav(2, 1, 4, &[1])).is_err());
        assert!(samples(&wav(1, 6, 16, &[0; 12])).is_err());
        let mut fast = wav(1, 1, 8, &[1]);
        fast[24..28].copy_from_slice(&96000_u32.to_le_bytes());
        assert!(samples(&fast).is_err());
    }

    #[test]
    fn damaged_sounds_do_not_panic() {
        let resource = sound(true, true).to_resource().unwrap();
        let file = sound(true, true).to_wav(Some(&resource)).unwrap();
        for (data, convert) in [
            (resource, to_wav as fn(&[u8]) -> Result<Vec<u8>>),
            (file, from_wav),
        ] {
            for index in 0..data.len() {
                for value in [0, 1, 0x7F, 0xFF] {
                    let mut damaged = data.clone();
                    damaged[index] = value;
                    let _ = convert(&damaged);
                }
                let _ = convert(&data[..index]);
            }
        }
    }
}
