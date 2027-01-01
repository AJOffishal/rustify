//! Windows PlayPlay fast block transform (clean-room Rust implementation).
//!
//! Implements the 13-round T-table cipher and countdown/state mutation of the
//! routine at `Spotify.dll` RVA `0x0e6ac3c`, using our extracted table blob in
//! `data/win_tables.bin`.

use std::sync::OnceLock;

const TABLE_COUNT: usize = 112;
const TABLE_SIZE: usize = 256;
const ROUNDS: usize = 13;

/// Table-group indices (0..27) for the four output words of each round.
const ROUND_GROUPS: [[usize; 4]; ROUNDS] = [
    [11, 10, 8, 9],
    [14, 13, 12, 15],
    [24, 27, 26, 25],
    [7, 5, 6, 4],
    [20, 23, 21, 22],
    [25, 26, 24, 27],
    [4, 6, 7, 5],
    [20, 22, 23, 21],
    [26, 24, 27, 25],
    [4, 5, 7, 6],
    [23, 20, 22, 21],
    [16, 18, 19, 17],
    [0, 1, 2, 3],
];

/// For each round, the input-byte index used by table slot `4*j + t`.
const ROUND_PERMS: [[usize; 16]; ROUNDS] = [
    [12, 13, 14, 15, 8, 9, 10, 11, 0, 1, 2, 3, 4, 5, 6, 7],
    [7, 4, 5, 6, 12, 13, 14, 15, 11, 8, 9, 10, 2, 3, 0, 1],
    [11, 7, 0, 15, 12, 8, 4, 1, 2, 13, 9, 5, 6, 3, 14, 10],
    [5, 3, 13, 10, 15, 8, 7, 1, 11, 6, 0, 14, 2, 12, 9, 4],
    [13, 7, 10, 1, 2, 14, 4, 11, 6, 9, 0, 12, 8, 3, 15, 5],
    [10, 12, 6, 0, 15, 5, 3, 9, 1, 11, 13, 7, 4, 2, 8, 14],
    [10, 0, 5, 12, 7, 14, 8, 2, 13, 11, 1, 6, 3, 4, 15, 9],
    [1, 15, 6, 9, 4, 11, 3, 13, 10, 2, 12, 7, 14, 5, 8, 0],
    [7, 9, 3, 13, 1, 15, 5, 11, 8, 2, 12, 6, 14, 4, 10, 0],
    [6, 12, 1, 8, 15, 0, 11, 5, 9, 7, 13, 2, 3, 10, 4, 14],
    [10, 2, 4, 15, 1, 7, 14, 9, 12, 11, 3, 5, 6, 13, 8, 0],
    [5, 15, 9, 3, 11, 1, 7, 13, 0, 6, 12, 10, 14, 8, 2, 4],
    [3, 0, 1, 2, 14, 15, 12, 13, 6, 7, 4, 5, 11, 8, 9, 10],
];

fn tables() -> &'static [u32] {
    static TABLES: OnceLock<Box<[u32]>> = OnceLock::new();
    TABLES.get_or_init(|| {
        let raw = include_bytes!("data/win_tables.bin");
        raw.chunks_exact(4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect::<Vec<_>>()
            .into_boxed_slice()
    })
}

#[inline]
fn read_u32(bytes: &[u8; 0x2e8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

/// Transform `state[0..16]` with the round keys in `state[0x10..0xe0]`.
pub(crate) fn block_transform(state: &[u8; 0x2e8], out: &mut [u8; 16]) {
    let tables = tables();
    debug_assert_eq!(tables.len(), TABLE_COUNT * TABLE_SIZE);
    let mut block = [0u8; 16];
    block.copy_from_slice(&state[..16]);

    for r in 0..ROUNDS {
        let mut next = [0u8; 16];
        for j in 0..4 {
            let mut value = read_u32(state, 0x10 + 16 * r + 4 * j);
            let group = ROUND_GROUPS[r][j];
            for t in 0..4 {
                let index = block[ROUND_PERMS[r][4 * j + t]] as usize;
                value ^= tables[(group * 4 + t) * TABLE_SIZE + index];
            }
            next[4 * j..4 * j + 4].copy_from_slice(&value.to_le_bytes());
        }
        block = next;
    }

    out.copy_from_slice(&block);
}

/// Apply the post-transform countdown and permutation-byte updates.
///
/// Returns `true` when the old countdown was zero, meaning the caller should
/// run the separate VM/reseed routine.
pub(crate) fn advance(state: &mut [u8; 0x2e8]) -> bool {
    let old = u16::from_le_bytes([state[0x2e0], state[0x2e1]]);
    state[0x2e0..0x2e2].copy_from_slice(&old.wrapping_sub(1).to_le_bytes());

    let last = state[0xf] as usize;
    state[0xf] = state[0xe0 + last];
    if old & 0xff == 0 {
        let prev = state[0xe] as usize;
        state[0xe] = state[0x1e0 + prev];
    }

    old == 0
}
