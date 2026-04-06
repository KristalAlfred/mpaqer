use crate::error::{Error, Result};

// ---------------------------------------------------------------------------
// Constant tables from the PKWARE DCL specification.
// These encode the Huffman trees for distance codes, length codes, and
// (for ASCII mode) literal byte codes.
// ---------------------------------------------------------------------------

const DIST_BITS: [u8; 0x40] = [
    0x02, 0x04, 0x04, 0x05, 0x05, 0x05, 0x05, 0x06, 0x06, 0x06, 0x06, 0x06, 0x06, 0x06, 0x06, 0x06,
    0x06, 0x06, 0x06, 0x06, 0x06, 0x06, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07,
    0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07,
    0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08,
];

const DIST_CODE: [u8; 0x40] = [
    0x03, 0x0D, 0x05, 0x19, 0x09, 0x11, 0x01, 0x3E, 0x1E, 0x2E, 0x0E, 0x36, 0x16, 0x26, 0x06, 0x3A,
    0x1A, 0x2A, 0x0A, 0x32, 0x12, 0x22, 0x42, 0x02, 0x7C, 0x3C, 0x5C, 0x1C, 0x6C, 0x2C, 0x4C, 0x0C,
    0x74, 0x34, 0x54, 0x14, 0x64, 0x24, 0x44, 0x04, 0x78, 0x38, 0x58, 0x18, 0x68, 0x28, 0x48, 0x08,
    0xF0, 0x70, 0xB0, 0x30, 0xD0, 0x50, 0x90, 0x10, 0xE0, 0x60, 0xA0, 0x20, 0xC0, 0x40, 0x80, 0x00,
];

const EX_LEN_BITS: [u8; 0x10] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
];

const LEN_BASE: [u16; 0x10] = [
    0x0000, 0x0001, 0x0002, 0x0003, 0x0004, 0x0005, 0x0006, 0x0007, 0x0008, 0x000A, 0x000E, 0x0016,
    0x0026, 0x0046, 0x0086, 0x0106,
];

const LEN_BITS: [u8; 0x10] = [
    0x03, 0x02, 0x03, 0x03, 0x04, 0x04, 0x04, 0x05, 0x05, 0x05, 0x05, 0x06, 0x06, 0x06, 0x07, 0x07,
];

const LEN_CODE: [u8; 0x10] = [
    0x05, 0x03, 0x01, 0x06, 0x0A, 0x02, 0x0C, 0x14, 0x04, 0x18, 0x08, 0x30, 0x10, 0x20, 0x40, 0x00,
];

#[rustfmt::skip]
const CH_BITS_ASC: [u8; 0x100] = [
    0x0B, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x08, 0x07, 0x0C, 0x0C, 0x07, 0x0C, 0x0C,
    0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0D, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C,
    0x04, 0x0A, 0x08, 0x0C, 0x0A, 0x0C, 0x0A, 0x08, 0x07, 0x07, 0x08, 0x09, 0x07, 0x06, 0x07, 0x08,
    0x07, 0x06, 0x07, 0x07, 0x07, 0x07, 0x08, 0x07, 0x07, 0x08, 0x08, 0x0C, 0x0B, 0x07, 0x09, 0x0B,
    0x0C, 0x06, 0x07, 0x06, 0x06, 0x05, 0x07, 0x08, 0x08, 0x06, 0x0B, 0x09, 0x06, 0x07, 0x06, 0x06,
    0x07, 0x0B, 0x06, 0x06, 0x06, 0x07, 0x09, 0x08, 0x09, 0x09, 0x0B, 0x08, 0x0B, 0x09, 0x0C, 0x08,
    0x0C, 0x05, 0x06, 0x06, 0x06, 0x05, 0x06, 0x06, 0x06, 0x05, 0x0B, 0x07, 0x05, 0x06, 0x05, 0x05,
    0x06, 0x0A, 0x05, 0x05, 0x05, 0x05, 0x08, 0x07, 0x08, 0x08, 0x0A, 0x0B, 0x0B, 0x0C, 0x0C, 0x0C,
    0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D,
    0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D,
    0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D,
    0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C,
    0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C,
    0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C,
    0x0D, 0x0C, 0x0D, 0x0D, 0x0D, 0x0C, 0x0D, 0x0D, 0x0D, 0x0C, 0x0D, 0x0D, 0x0D, 0x0D, 0x0C, 0x0D,
    0x0D, 0x0D, 0x0C, 0x0C, 0x0C, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D, 0x0D,
];

#[rustfmt::skip]
const CH_CODE_ASC: [u16; 0x100] = [
    0x0490, 0x0FE0, 0x07E0, 0x0BE0, 0x03E0, 0x0DE0, 0x05E0, 0x09E0,
    0x01E0, 0x00B8, 0x0062, 0x0EE0, 0x06E0, 0x0022, 0x0AE0, 0x02E0,
    0x0CE0, 0x04E0, 0x08E0, 0x00E0, 0x0F60, 0x0760, 0x0B60, 0x0360,
    0x0D60, 0x0560, 0x1240, 0x0960, 0x0160, 0x0E60, 0x0660, 0x0A60,
    0x000F, 0x0250, 0x0038, 0x0260, 0x0050, 0x0C60, 0x0390, 0x00D8,
    0x0042, 0x0002, 0x0058, 0x01B0, 0x007C, 0x0029, 0x003C, 0x0098,
    0x005C, 0x0009, 0x001C, 0x006C, 0x002C, 0x004C, 0x0018, 0x000C,
    0x0074, 0x00E8, 0x0068, 0x0460, 0x0090, 0x0034, 0x00B0, 0x0710,
    0x0860, 0x0031, 0x0054, 0x0011, 0x0021, 0x0017, 0x0014, 0x00A8,
    0x0028, 0x0001, 0x0310, 0x0130, 0x003E, 0x0064, 0x001E, 0x002E,
    0x0024, 0x0510, 0x000E, 0x0036, 0x0016, 0x0044, 0x0030, 0x00C8,
    0x01D0, 0x00D0, 0x0110, 0x0048, 0x0610, 0x0150, 0x0060, 0x0088,
    0x0FA0, 0x0007, 0x0026, 0x0006, 0x003A, 0x001B, 0x001A, 0x002A,
    0x000A, 0x000B, 0x0210, 0x0004, 0x0013, 0x0032, 0x0003, 0x001D,
    0x0012, 0x0190, 0x000D, 0x0015, 0x0005, 0x0019, 0x0008, 0x0078,
    0x00F0, 0x0070, 0x0290, 0x0410, 0x0010, 0x07A0, 0x0BA0, 0x03A0,
    0x0240, 0x1C40, 0x0C40, 0x1440, 0x0440, 0x1840, 0x0840, 0x1040,
    0x0040, 0x1F80, 0x0F80, 0x1780, 0x0780, 0x1B80, 0x0B80, 0x1380,
    0x0380, 0x1D80, 0x0D80, 0x1580, 0x0580, 0x1980, 0x0980, 0x1180,
    0x0180, 0x1E80, 0x0E80, 0x1680, 0x0680, 0x1A80, 0x0A80, 0x1280,
    0x0280, 0x1C80, 0x0C80, 0x1480, 0x0480, 0x1880, 0x0880, 0x1080,
    0x0080, 0x1F00, 0x0F00, 0x1700, 0x0700, 0x1B00, 0x0B00, 0x1300,
    0x0DA0, 0x05A0, 0x09A0, 0x01A0, 0x0EA0, 0x06A0, 0x0AA0, 0x02A0,
    0x0CA0, 0x04A0, 0x08A0, 0x00A0, 0x0F20, 0x0720, 0x0B20, 0x0320,
    0x0D20, 0x0520, 0x0920, 0x0120, 0x0E20, 0x0620, 0x0A20, 0x0220,
    0x0C20, 0x0420, 0x0820, 0x0020, 0x0FC0, 0x07C0, 0x0BC0, 0x03C0,
    0x0DC0, 0x05C0, 0x09C0, 0x01C0, 0x0EC0, 0x06C0, 0x0AC0, 0x02C0,
    0x0CC0, 0x04C0, 0x08C0, 0x00C0, 0x0F40, 0x0740, 0x0B40, 0x0340,
    0x0300, 0x0D40, 0x1D00, 0x0D00, 0x1500, 0x0540, 0x0500, 0x1900,
    0x0900, 0x0940, 0x1100, 0x0100, 0x1E00, 0x0E00, 0x0140, 0x1600,
    0x0600, 0x1A00, 0x0E40, 0x0640, 0x0A40, 0x0A00, 0x1200, 0x0200,
    0x1C00, 0x0C00, 0x1400, 0x0400, 0x1800, 0x0800, 0x1000, 0x0000,
];

// ---------------------------------------------------------------------------
// Compression types
// ---------------------------------------------------------------------------

const CMP_BINARY: u8 = 0;
const CMP_ASCII: u8 = 1;

// ---------------------------------------------------------------------------
// Sentinel values returned by the literal decoder
// ---------------------------------------------------------------------------

/// Literal values 0x000..0x0FF are uncompressed bytes.
/// 0x100..0x304 are repetition lengths (length = value - 0xFE).
const END_OF_STREAM: u32 = 0x305;
const DECODE_ERROR: u32 = 0x306;

// ---------------------------------------------------------------------------
// Bit reader -- pulls bits LSB-first from the input stream
// ---------------------------------------------------------------------------

struct BitReader<'a> {
    input: &'a [u8],
    pos: usize,
    bit_buf: u32,
    extra_bits: u32,
}

impl<'a> BitReader<'a> {
    fn new(input: &'a [u8], initial_byte: u8) -> Self {
        Self {
            input,
            pos: 0,
            bit_buf: initial_byte as u32,
            extra_bits: 0,
        }
    }

    /// Consume `n` bits from the buffer, refilling from input when needed.
    /// Returns false on unexpected end-of-stream.
    fn consume(&mut self, n: u32) -> bool {
        if n <= self.extra_bits {
            self.extra_bits -= n;
            self.bit_buf >>= n;
            return true;
        }

        self.bit_buf >>= self.extra_bits;

        if self.pos >= self.input.len() {
            return false;
        }

        self.bit_buf |= (self.input[self.pos] as u32) << 8;
        self.pos += 1;
        self.bit_buf >>= n - self.extra_bits;
        self.extra_bits = self.extra_bits + 8 - n;
        true
    }

    /// Peek at the lowest `n` bits without consuming them.
    fn peek(&self, n: u32) -> u32 {
        self.bit_buf & ((1 << n) - 1)
    }
}

// ---------------------------------------------------------------------------
// ASCII-mode decode tables -- built at runtime from the constant tables
// ---------------------------------------------------------------------------

struct AsciiTables {
    /// Mutable copy; GenAscTabs adjusts bit counts for multi-level entries.
    ch_bits_asc: [u8; 0x100],
    /// First-level lookup (codes with <= 8 bits).
    lookup_8bit: [u8; 0x100],
    /// Second-level lookup for codes whose low 6 bits are non-zero (shifted >> 4).
    lookup_6bit: [u8; 0x100],
    /// Third-level lookup for codes whose low 6 bits are zero but low byte is non-zero (shifted >> 6).
    lookup_7bit: [u8; 0x80],
    /// Fourth-level lookup for codes whose low byte is zero (shifted >> 8).
    lookup_hi: [u8; 0x100],
}

impl AsciiTables {
    fn build() -> Self {
        let mut tbl = AsciiTables {
            ch_bits_asc: CH_BITS_ASC,
            lookup_8bit: [0; 0x100],
            lookup_6bit: [0; 0x100],
            lookup_7bit: [0; 0x80],
            lookup_hi: [0; 0x100],
        };

        // Walk codes from 0xFF down to 0x00 (matching the C iteration order,
        // which matters because later entries can overwrite earlier ones).
        for count in (0u16..=0xFF).rev() {
            let code = CH_CODE_ASC[count as usize];
            let bits = tbl.ch_bits_asc[count as usize];

            if bits <= 8 {
                let step = 1usize << bits;
                let mut acc = code as usize;
                while acc < 0x100 {
                    tbl.lookup_8bit[acc] = count as u8;
                    acc += step;
                }
            } else if (code & 0xFF) != 0 {
                tbl.lookup_8bit[code as usize & 0xFF] = 0xFF;

                if code & 0x3F != 0 {
                    let adjusted = bits - 4;
                    tbl.ch_bits_asc[count as usize] = adjusted;
                    let step = 1usize << adjusted;
                    let mut acc = (code >> 4) as usize;
                    while acc < 0x100 {
                        tbl.lookup_6bit[acc] = count as u8;
                        acc += step;
                    }
                } else {
                    let adjusted = bits - 6;
                    tbl.ch_bits_asc[count as usize] = adjusted;
                    let step = 1usize << adjusted;
                    let mut acc = (code >> 6) as usize;
                    while acc < 0x80 {
                        tbl.lookup_7bit[acc] = count as u8;
                        acc += step;
                    }
                }
            } else {
                let adjusted = bits - 8;
                tbl.ch_bits_asc[count as usize] = adjusted;
                let step = 1usize << adjusted;
                let mut acc = (code >> 8) as usize;
                while acc < 0x100 {
                    tbl.lookup_hi[acc] = count as u8;
                    acc += step;
                }
            }
        }

        tbl
    }
}

// ---------------------------------------------------------------------------
// Decode-table builder (GenDecodeTabs equivalent)
//
// Builds a 256-entry reverse lookup: for each possible 8-bit peek value,
// stores the index of the code that matches.
// ---------------------------------------------------------------------------

fn build_decode_table(codes: &[u8], bit_lengths: &[u8]) -> [u8; 0x100] {
    let mut table = [0u8; 0x100];
    for i in 0..codes.len() {
        let step = 1usize << bit_lengths[i];
        let mut idx = codes[i] as usize;
        while idx < 0x100 {
            table[idx] = i as u8;
            idx += step;
        }
    }
    table
}

// ---------------------------------------------------------------------------
// Decompression state
// ---------------------------------------------------------------------------

struct Decompressor<'a> {
    reader: BitReader<'a>,
    compression_type: u8,
    dict_size_bits: u32,
    length_codes: [u8; 0x100],
    dist_pos_codes: [u8; 0x100],
    ascii_tables: Option<AsciiTables>,
    /// Circular output buffer: [0..0x1000) holds history, [0x1000..) is current output.
    circle_buf: Vec<u8>,
    circle_pos: usize,
}

impl<'a> Decompressor<'a> {
    fn new(input: &'a [u8]) -> Result<Self> {
        if input.len() < 4 {
            return Err(Error::Decompression("pkware: input too short".into()));
        }

        let compression_type = input[0];
        let dict_size_bits = input[1] as u32;
        let initial_byte = input[2];
        let stream = &input[3..];

        if !(4..=6).contains(&dict_size_bits) {
            return Err(Error::Decompression(format!(
                "pkware: invalid dictionary size bits {dict_size_bits}"
            )));
        }

        if compression_type != CMP_BINARY && compression_type != CMP_ASCII {
            return Err(Error::Decompression(format!(
                "pkware: unknown compression type {compression_type}"
            )));
        }

        let ascii_tables = if compression_type == CMP_ASCII {
            Some(AsciiTables::build())
        } else {
            None
        };

        let length_codes = build_decode_table(&LEN_CODE, &LEN_BITS);
        let dist_pos_codes = build_decode_table(&DIST_CODE, &DIST_BITS);

        // 0x2204 bytes: 0x1000 history + 0x1000 output + 0x204 overflow for long repetitions
        let circle_buf = vec![0u8; 0x2204];

        Ok(Self {
            reader: BitReader::new(stream, initial_byte),
            compression_type,
            dict_size_bits,
            length_codes,
            dist_pos_codes,
            ascii_tables,
            circle_buf,
            circle_pos: 0x1000,
        })
    }

    /// Decode one literal or length code from the compressed stream.
    fn decode_literal(&mut self) -> u32 {
        // Bit 0 distinguishes literal bytes (0) from length codes (1).
        if self.reader.peek(1) == 1 {
            if !self.reader.consume(1) {
                return DECODE_ERROR;
            }

            let length_code = self.length_codes[self.reader.peek(8) as usize] as usize;
            if !self.reader.consume(LEN_BITS[length_code] as u32) {
                return DECODE_ERROR;
            }

            let extra = EX_LEN_BITS[length_code] as u32;
            if extra != 0 {
                let extra_length = self.reader.peek(extra);
                if !self.reader.consume(extra) {
                    // The C code tolerates end-of-stream here only if the
                    // combined code equals the final stream-end marker.
                    if (length_code as u32 + extra_length) != 0x10E {
                        return DECODE_ERROR;
                    }
                }
                return LEN_BASE[length_code] as u32 + extra_length + 0x100;
            }

            return length_code as u32 + 0x100;
        }

        if !self.reader.consume(1) {
            return DECODE_ERROR;
        }

        if self.compression_type == CMP_BINARY {
            let byte = self.reader.peek(8);
            if !self.reader.consume(8) {
                return DECODE_ERROR;
            }
            return byte;
        }

        // ASCII mode: multi-level lookup
        self.decode_ascii_literal()
    }

    fn decode_ascii_literal(&mut self) -> u32 {
        let ascii = self.ascii_tables.as_ref().unwrap();

        let value;
        if self.reader.peek(8) != 0 {
            let v = ascii.lookup_8bit[self.reader.peek(8) as usize];
            if v == 0xFF {
                if self.reader.peek(6) != 0 {
                    if !self.reader.consume(4) {
                        return DECODE_ERROR;
                    }
                    value = ascii.lookup_6bit[self.reader.peek(8) as usize] as u32;
                } else {
                    if !self.reader.consume(6) {
                        return DECODE_ERROR;
                    }
                    value = ascii.lookup_7bit[self.reader.peek(7) as usize] as u32;
                }
            } else {
                value = v as u32;
            }
        } else {
            if !self.reader.consume(8) {
                return DECODE_ERROR;
            }
            value = ascii.lookup_hi[self.reader.peek(8) as usize] as u32;
        }

        if !self
            .reader
            .consume(ascii.ch_bits_asc[value as usize] as u32)
        {
            return DECODE_ERROR;
        }
        value
    }

    /// Decode the backward distance for a repetition.
    fn decode_distance(&mut self, rep_length: u32) -> Option<u32> {
        let dist_pos_code = self.dist_pos_codes[self.reader.peek(8) as usize] as usize;
        if !self.reader.consume(DIST_BITS[dist_pos_code] as u32) {
            return None;
        }

        let distance = if rep_length == 2 {
            // Short repetitions use only 2 distance bits
            let d = (dist_pos_code as u32) << 2 | self.reader.peek(2);
            if !self.reader.consume(2) {
                return None;
            }
            d
        } else {
            let d = (dist_pos_code as u32) << self.dict_size_bits
                | self.reader.peek(self.dict_size_bits);
            if !self.reader.consume(self.dict_size_bits) {
                return None;
            }
            d
        };

        Some(distance + 1)
    }

    /// Run the main decompression loop, writing results into `output`.
    fn expand(&mut self, output: &mut Vec<u8>, expected_size: usize) -> Result<()> {
        loop {
            let literal = self.decode_literal();

            if literal >= END_OF_STREAM {
                if literal == DECODE_ERROR {
                    return Err(Error::Decompression(
                        "pkware: corrupt compressed data".into(),
                    ));
                }
                break;
            }

            if literal >= 0x100 {
                let rep_length = literal - 0xFE;
                let distance = self
                    .decode_distance(rep_length)
                    .ok_or_else(|| Error::Decompression("pkware: corrupt distance code".into()))?;

                // Copy from history; the source may overlap the destination
                // (e.g., run-length encoding of repeated bytes).
                let src_start = self.circle_pos - distance as usize;
                for i in 0..rep_length as usize {
                    self.circle_buf[self.circle_pos + i] = self.circle_buf[src_start + i];
                }
                self.circle_pos += rep_length as usize;
            } else {
                self.circle_buf[self.circle_pos] = literal as u8;
                self.circle_pos += 1;
            }

            // Flush when the output half of the circular buffer is full
            if self.circle_pos >= 0x2000 {
                output.extend_from_slice(&self.circle_buf[0x1000..0x2000]);

                // Slide: move the current output half to the history half
                // so back-references into recent output still work.
                let overflow = self.circle_pos - 0x1000;
                self.circle_buf.copy_within(0x1000..0x1000 + overflow, 0);
                self.circle_pos -= 0x1000;
            }

            if output.len() >= expected_size {
                break;
            }
        }

        // Flush remaining bytes
        if self.circle_pos > 0x1000 {
            output.extend_from_slice(&self.circle_buf[0x1000..self.circle_pos]);
        }

        Ok(())
    }
}

/// Decompress PKWARE DCL (explode) compressed data.
pub fn decompress(input: &[u8], output: &mut Vec<u8>, expected_size: usize) -> Result<()> {
    output.clear();
    output.reserve(expected_size);
    let mut state = Decompressor::new(input)?;
    state.expand(output, expected_size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_input() {
        let mut out = Vec::new();
        assert!(decompress(&[], &mut out, 10).is_err());
    }

    #[test]
    fn rejects_invalid_dict_size() {
        let mut out = Vec::new();
        // dict_size_bits = 3 is invalid (must be 4, 5, or 6)
        assert!(decompress(&[0x00, 0x03, 0x00, 0x00], &mut out, 10).is_err());
        // dict_size_bits = 7 is invalid
        assert!(decompress(&[0x00, 0x07, 0x00, 0x00], &mut out, 10).is_err());
    }

    #[test]
    fn rejects_invalid_compression_type() {
        let mut out = Vec::new();
        assert!(decompress(&[0x02, 0x04, 0x00, 0x00], &mut out, 10).is_err());
    }

    #[test]
    fn build_decode_table_roundtrips() {
        let table = build_decode_table(&LEN_CODE, &LEN_BITS);
        // Verify a known mapping: LEN_CODE[0] = 0x05, LEN_BITS[0] = 3
        // So table[0x05] should be 0
        assert_eq!(table[0x05], 0);
    }

    #[test]
    fn ascii_tables_build_does_not_panic() {
        let _ = AsciiTables::build();
    }
}
