use crate::types::*;
use std::sync::LazyLock;

const STORM_BUFFER_SIZE: usize = 0x500;

/// Precomputed lookup table used by MPQ hashing and encryption.
static STORM_BUFFER: LazyLock<[u32; STORM_BUFFER_SIZE]> = LazyLock::new(|| {
    let mut buf = [0u32; STORM_BUFFER_SIZE];
    let mut seed: u32 = 0x0010_0001;

    for index1 in 0..0x100u32 {
        let mut index2 = index1;
        for _ in 0..5 {
            seed = seed.wrapping_mul(125).wrapping_add(3) % 0x2A_AAAB;
            let temp1 = (seed & 0xFFFF) << 16;
            seed = seed.wrapping_mul(125).wrapping_add(3) % 0x2A_AAAB;
            let temp2 = seed & 0xFFFF;
            buf[index2 as usize] = temp1 | temp2;
            index2 += 0x100;
        }
    }
    buf
});

/// ASCII uppercase table that also maps `/` (0x2F) to `\` (0x5C).
const fn build_upper_table() -> [u8; 256] {
    let mut table = [0u8; 256];
    let mut i = 0u16;
    while i < 256 {
        table[i as usize] = i as u8;
        i += 1;
    }
    // Map lowercase to uppercase
    let mut c = b'a';
    while c <= b'z' {
        table[c as usize] = c - 32;
        c += 1;
    }
    // Map '/' to '\\'
    table[0x2F] = 0x5C;
    table
}

static UPPER_TABLE: [u8; 256] = build_upper_table();

/// Hash a file name using one of the MPQ hash types.
///
/// `hash_type` should be one of `HASH_TABLE_INDEX`, `HASH_NAME_A`,
/// `HASH_NAME_B`, or `HASH_FILE_KEY`.
pub fn hash_string(name: &str, hash_type: u32) -> u32 {
    let buf = &*STORM_BUFFER;
    let mut seed1: u32 = 0x7FED_7FED;
    let mut seed2: u32 = 0xEEEE_EEEE;

    for &b in name.as_bytes() {
        let ch = UPPER_TABLE[b as usize] as u32;
        seed1 = buf[(hash_type + ch) as usize] ^ seed1.wrapping_add(seed2);
        seed2 = ch
            .wrapping_add(seed1)
            .wrapping_add(seed2)
            .wrapping_add(seed2 << 5)
            .wrapping_add(3);
    }
    seed1
}

/// Decrypt a block of data in-place. `data` length must be a multiple of 4.
pub fn decrypt_block(data: &mut [u8], mut key: u32) {
    let buf = &*STORM_BUFFER;
    let mut seed2: u32 = 0xEEEE_EEEE;

    // Process 4 bytes at a time
    for chunk in data.chunks_exact_mut(4) {
        seed2 = seed2.wrapping_add(buf[(HASH_KEY2_MIX + (key & 0xFF)) as usize]);
        let encrypted = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let decrypted = encrypted ^ key.wrapping_add(seed2);
        chunk.copy_from_slice(&decrypted.to_le_bytes());
        key = ((!key << 0x15).wrapping_add(0x1111_1111)) | (key >> 0x0B);
        seed2 = decrypted
            .wrapping_add(seed2)
            .wrapping_add(seed2 << 5)
            .wrapping_add(3);
    }
}

/// Encrypt a block of data in-place. `data` length must be a multiple of 4.
pub fn encrypt_block(data: &mut [u8], mut key: u32) {
    let buf = &*STORM_BUFFER;
    let mut seed2: u32 = 0xEEEE_EEEE;

    for chunk in data.chunks_exact_mut(4) {
        seed2 = seed2.wrapping_add(buf[(HASH_KEY2_MIX + (key & 0xFF)) as usize]);
        let plain = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let encrypted = plain ^ key.wrapping_add(seed2);
        chunk.copy_from_slice(&encrypted.to_le_bytes());
        key = ((!key << 0x15).wrapping_add(0x1111_1111)) | (key >> 0x0B);
        seed2 = plain
            .wrapping_add(seed2)
            .wrapping_add(seed2 << 5)
            .wrapping_add(3);
    }
}

/// Compute the decryption key for a file given its name and block entry info.
pub fn file_key(name: &str, offset: u64, file_size: u32, flags: FileFlags) -> u32 {
    let plain_name = plain_file_name(name);
    let mut key = hash_string(plain_name, HASH_FILE_KEY);
    if flags.contains(FileFlags::KEY_V2) {
        key = (key.wrapping_add(offset as u32)) ^ file_size;
    }
    key
}

/// Extract the plain file name (after last `\` or `/`).
fn plain_file_name(name: &str) -> &str {
    name.rsplit_once('\\')
        .or_else(|| name.rsplit_once('/'))
        .map(|(_, name)| name)
        .unwrap_or(name)
}

/// Attempt to detect the encryption key from encrypted sector offset data.
///
/// The first DWORD of the sector offset table is always the size of the offset
/// table itself (number_of_sectors + 1) * 4. The second DWORD must be <= sector_size + first.
/// The key used for the sector offset table is `file_key - 1`.
pub fn detect_key_from_sector_offsets(
    encrypted_data: &[u8],
    sector_count_plus_one: u32,
    sector_size: u32,
) -> Option<u32> {
    if encrypted_data.len() < 8 {
        return None;
    }

    let enc0 = u32::from_le_bytes(encrypted_data[0..4].try_into().unwrap());
    let enc1 = u32::from_le_bytes(encrypted_data[4..8].try_into().unwrap());
    let buf = &*STORM_BUFFER;

    // The decrypted value of the first DWORD is the table size
    let decrypted0 = sector_count_plus_one * 4;
    let decrypted1_max = decrypted0 + sector_size;

    let key1_plus_key2 = (enc0 ^ decrypted0).wrapping_sub(0xEEEE_EEEE);

    for i in 0..0x100u32 {
        let key1 = key1_plus_key2.wrapping_sub(buf[(HASH_KEY2_MIX + i) as usize]);
        let mut key2: u32 = 0xEEEE_EEEE;

        key2 = key2.wrapping_add(buf[(HASH_KEY2_MIX + (key1 & 0xFF)) as usize]);
        let test0 = enc0 ^ key1.wrapping_add(key2);

        if test0 == decrypted0 {
            // This is the sector offset table key (file_key - 1), so add 1
            let save_key = key1.wrapping_add(1);

            let next_key1 = ((!key1 << 0x15).wrapping_add(0x1111_1111)) | (key1 >> 0x0B);
            let next_key2 = test0
                .wrapping_add(key2)
                .wrapping_add(key2 << 5)
                .wrapping_add(3);

            let key2_mod =
                next_key2.wrapping_add(buf[(HASH_KEY2_MIX + (next_key1 & 0xFF)) as usize]);
            let test1 = enc1 ^ next_key1.wrapping_add(key2_mod);

            if test1 <= decrypted1_max {
                return Some(save_key);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_table_key() {
        assert_eq!(hash_string("(hash table)", HASH_FILE_KEY), KEY_HASH_TABLE);
    }

    #[test]
    fn block_table_key() {
        assert_eq!(hash_string("(block table)", HASH_FILE_KEY), KEY_BLOCK_TABLE);
    }

    #[test]
    fn encrypt_decrypt_roundtrip() {
        let original: Vec<u8> = (0..64).collect();
        let mut data = original.clone();
        let key = 0xDEAD_BEEF;

        encrypt_block(&mut data, key);
        assert_ne!(data, original);

        decrypt_block(&mut data, key);
        assert_eq!(data, original);
    }

    #[test]
    fn hash_string_known_values() {
        // listfile hash for table index
        let idx = hash_string("(listfile)", HASH_TABLE_INDEX);
        let ha = hash_string("(listfile)", HASH_NAME_A);
        let hb = hash_string("(listfile)", HASH_NAME_B);
        // These are deterministic — just ensure they're stable
        assert_ne!(idx, 0);
        assert_ne!(ha, 0);
        assert_ne!(hb, 0);
        assert_ne!(idx, ha);
    }

    #[test]
    fn slash_to_backslash() {
        let a = hash_string("path/to/file", HASH_TABLE_INDEX);
        let b = hash_string("path\\to\\file", HASH_TABLE_INDEX);
        assert_eq!(a, b);
    }

    #[test]
    fn case_insensitive() {
        let a = hash_string("Interface\\FrameXML\\UIParent.lua", HASH_TABLE_INDEX);
        let b = hash_string("interface\\framexml\\uiparent.lua", HASH_TABLE_INDEX);
        assert_eq!(a, b);
    }

    #[test]
    fn plain_name_extraction() {
        assert_eq!(plain_file_name("path\\to\\file.txt"), "file.txt");
        assert_eq!(plain_file_name("path/to/file.txt"), "file.txt");
        assert_eq!(plain_file_name("file.txt"), "file.txt");
    }
}
