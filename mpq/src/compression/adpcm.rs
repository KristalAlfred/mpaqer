use crate::error::{Error, Result};

/// IMA ADPCM step size table (89 entries).
#[rustfmt::skip]
const STEP_SIZE_TABLE: [i32; 89] = [
        7,     8,     9,    10,    11,    12,    13,    14,
       16,    17,    19,    21,    23,    25,    28,    31,
       34,    37,    41,    45,    50,    55,    60,    66,
       73,    80,    88,    97,   107,   118,   130,   143,
      157,   173,   190,   209,   230,   253,   279,   307,
      337,   371,   408,   449,   494,   544,   598,   658,
      724,   796,   876,   963,  1060,  1166,  1282,  1411,
     1552,  1707,  1878,  2066,  2272,  2499,  2749,  3024,
     3327,  3660,  4026,  4428,  4871,  5358,  5894,  6484,
     7132,  7845,  8630,  9493, 10442, 11487, 12635, 13899,
    15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];

/// Step index adjustment table (32 entries, indexed by encoded sample & 0x1F).
#[rustfmt::skip]
const NEXT_STEP_TABLE: [i32; 32] = [
    -1, 0, -1, 4, -1, 2, -1, 6,
    -1, 1, -1, 5, -1, 3, -1, 7,
    -1, 1, -1, 5, -1, 3, -1, 7,
    -1, 2, -1, 4, -1, 6, -1, 8,
];

fn get_next_step_index(step_index: i32, encoded_sample: u8) -> i16 {
    let idx = step_index + NEXT_STEP_TABLE[(encoded_sample & 0x1F) as usize];
    idx.clamp(0, 88) as i16
}

fn decode_sample(predicted: i32, encoded: u8, step_size: i32, mut difference: i32) -> i16 {
    if encoded & 0x01 != 0 {
        difference += step_size;
    }
    if encoded & 0x02 != 0 {
        difference += step_size >> 1;
    }
    if encoded & 0x04 != 0 {
        difference += step_size >> 2;
    }
    if encoded & 0x08 != 0 {
        difference += step_size >> 3;
    }
    if encoded & 0x10 != 0 {
        difference += step_size >> 4;
    }
    if encoded & 0x20 != 0 {
        difference += step_size >> 5;
    }

    // Sign bit at 0x40
    let result = if encoded & 0x40 != 0 {
        predicted - difference
    } else {
        predicted + difference
    };
    result.clamp(-32768, 32767) as i16
}

const INITIAL_STEP_INDEX: i16 = 0x2C;

/// Decompress IMA ADPCM data with the given channel count (1 = mono, 2 = stereo).
pub fn decompress(
    input: &[u8],
    output: &mut Vec<u8>,
    expected_size: usize,
    channels: usize,
) -> Result<()> {
    if input.len() < 2 + channels * 2 {
        return Err(Error::Decompression("adpcm: input too short".into()));
    }

    output.clear();
    output.reserve(expected_size);

    let mut in_pos = 0;

    // First byte is always 0, second is bit shift (compression level - 1)
    let _zero = input[in_pos];
    in_pos += 1;
    let bit_shift = input[in_pos];
    in_pos += 1;

    let mut predicted_samples = [0i16; 2];
    let mut step_indexes = [INITIAL_STEP_INDEX; 2];

    // Read initial sample for each channel
    for predicted in predicted_samples.iter_mut().take(channels) {
        if in_pos + 2 > input.len() {
            return Err(Error::Decompression(
                "adpcm: truncated initial samples".into(),
            ));
        }
        let sample = i16::from_le_bytes([input[in_pos], input[in_pos + 1]]);
        in_pos += 2;
        *predicted = sample;
        output.extend_from_slice(&sample.to_le_bytes());
    }

    let mut channel_index = channels - 1; // Will wrap to 0 on first iteration

    while in_pos < input.len() && output.len() < expected_size {
        let encoded = input[in_pos];
        in_pos += 1;

        channel_index = (channel_index + 1) % channels;

        if encoded == 0x80 {
            // Step index decrease marker
            if step_indexes[channel_index] != 0 {
                step_indexes[channel_index] -= 1;
            }
            output.extend_from_slice(&predicted_samples[channel_index].to_le_bytes());
        } else if encoded == 0x81 {
            // Step index increase marker
            step_indexes[channel_index] += 8;
            if step_indexes[channel_index] > 0x58 {
                step_indexes[channel_index] = 0x58;
            }
            // Stay on same channel next pass
            channel_index = (channel_index + 1) % channels;
        } else {
            let step_index = step_indexes[channel_index] as usize;
            let step_size = STEP_SIZE_TABLE[step_index];

            predicted_samples[channel_index] = decode_sample(
                predicted_samples[channel_index] as i32,
                encoded,
                step_size,
                step_size >> bit_shift,
            );

            output.extend_from_slice(&predicted_samples[channel_index].to_le_bytes());

            step_indexes[channel_index] = get_next_step_index(step_index as i32, encoded);
        }
    }

    output.truncate(expected_size);
    Ok(())
}

/// Decompress mono ADPCM.
pub fn decompress_mono(input: &[u8], output: &mut Vec<u8>, expected_size: usize) -> Result<()> {
    decompress(input, output, expected_size, 1)
}

/// Decompress stereo ADPCM.
pub fn decompress_stereo(input: &[u8], output: &mut Vec<u8>, expected_size: usize) -> Result<()> {
    decompress(input, output, expected_size, 2)
}
