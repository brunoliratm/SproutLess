//! Streaming reader for our fixed-format stereo IMA ADPCM music assets.
//! A four-bar phrase always starts at a block header. Jumping to a cue or
//! looping needs no buffer, seek table, heap allocation or file I/O.
const RATE: usize = 32_000;
const BLOCK: usize = 1024;
const FRAMES: usize = BLOCK - 8 + 1;

#[derive(Clone, Copy)]
pub(super) struct Track {
    data: &'static [u8],
    phrase: usize,
    repeat: usize,
}

impl Track {
    pub(super) const fn new(wav: &'static [u8], phrases: usize, repeat: usize) -> Self {
        const fn word(bytes: &[u8], offset: usize) -> u32 {
            u32::from_le_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ])
        }
        // Little-endian WAV, IMA/DVI ADPCM, two channels, four bits per channel.
        assert!(word(wav, 0) == u32::from_le_bytes(*b"RIFF"));
        assert!(word(wav, 8) == u32::from_le_bytes(*b"WAVE"));
        assert!(word(wav, 12) == u32::from_le_bytes(*b"fmt ") && word(wav, 16) == 20);
        assert!(word(wav, 20) == 0x0002_0011 && word(wav, 24) == RATE as u32);
        assert!(word(wav, 32) == 0x0004_0000 + BLOCK as u32);
        assert!(word(wav, 36) == (FRAMES as u32) << 16 | 2);
        assert!(word(wav, 40) == u32::from_le_bytes(*b"fact") && word(wav, 44) == 4);
        assert!(word(wav, 52) == u32::from_le_bytes(*b"data"));
        let (_, data) = wav.split_at(60);
        assert!(data.len() == word(wav, 56) as usize && data.len() % (BLOCK * phrases) == 0);
        let frames = data.len() / BLOCK * FRAMES;
        assert!(frames > 0 && word(wav, 48) as usize == frames && repeat < phrases);
        let phrase = frames / phrases;
        Self {
            data,
            phrase,
            repeat: phrase * repeat,
        }
    }

    pub(super) fn beat(self) -> f32 {
        self.phrase as f32 / (RATE * 16) as f32
    }

    pub(super) fn play(self, phrase: usize, device_rate: f32) -> Stream {
        let mut stream = Stream {
            track: self,
            position: phrase * self.phrase,
            channels: [Channel::default(); 2],
            from: [0.; 2],
            to: [0.; 2],
            phase: 0.,
            increment: RATE as f32 / device_rate,
        };
        stream.from = stream.read();
        stream.to = stream.read();
        stream
    }
}

#[derive(Default, Clone, Copy)]
struct Channel {
    value: i32,
    index: usize,
}

impl Channel {
    fn decode(&mut self, code: u8) {
        const STEPS: [i32; 89] = [
            7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55,
            60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307,
            337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411,
            1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358,
            5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500,
            20350, 22385, 24623, 27086, 29794, 32767,
        ];
        const DELTA: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
        let n = (code & 7) as usize;
        // IMA-WAV rounds each term separately. A single final division
        // introduces a small bias that accumulates through the entire block.
        let step = STEPS[self.index];
        let mut d = step >> 3;
        if n & 4 != 0 {
            d += step;
        }
        if n & 2 != 0 {
            d += step >> 1;
        }
        if n & 1 != 0 {
            d += step >> 2;
        }
        self.value = (self.value + if code & 8 == 0 { d } else { -d }).clamp(-32768, 32767);
        self.index = (self.index as i32 + DELTA[n]).clamp(0, 88) as usize;
    }
}

#[cfg(test)]
#[test]
fn ima_wav_matches_reference_predictor_rounding() {
    let mut channel = Channel {
        value: 178,
        index: 0,
    };
    // First left-channel group from the forge, decoded with FFmpeg.
    let pcm = [7, 7, 7, 5, 8, 5, 1, 2].map(|code| {
        channel.decode(code);
        channel.value
    });
    assert_eq!(pcm, [189, 219, 282, 382, 369, 502, 554, 635]);
}

pub(super) struct Stream {
    track: Track,
    position: usize,
    channels: [Channel; 2],
    from: [f32; 2],
    to: [f32; 2],
    phase: f32,
    increment: f32,
}

impl Stream {
    pub(super) fn first_phrase(&self) -> bool {
        self.position < self.track.phrase
    }

    fn read(&mut self) -> [f32; 2] {
        let data = self.track.data;
        let block = self.position / FRAMES * BLOCK;
        let offset = self.position % FRAMES;
        if offset == 0 {
            for (i, c) in self.channels.iter_mut().enumerate() {
                let p = block + 4 * i;
                c.value = i16::from_le_bytes([data[p], data[p + 1]]) as i32;
                c.index = data[p + 2].min(88) as usize;
            }
        } else {
            // The left and right channels alternate in groups of eight codes.
            let k = offset - 1;
            let p = block + 8 + (k / 8) * 8 + (k % 8) / 2;
            for (i, c) in self.channels.iter_mut().enumerate() {
                c.decode(data[p + 4 * i] >> (4 * (k % 2)));
            }
        }
        self.position += 1;
        if self.position == data.len() / BLOCK * FRAMES {
            self.position = self.track.repeat;
        }
        self.channels.map(|c| c.value as f32 / 32768.)
    }

    pub(super) fn sample(&mut self) -> [f32; 2] {
        let frame =
            std::array::from_fn(|i| self.from[i] + self.phase * (self.to[i] - self.from[i]));
        self.phase += self.increment;
        while self.phase >= 1. {
            self.phase -= 1.;
            self.from = self.to;
            self.to = self.read();
        }
        frame
    }
}
