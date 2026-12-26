/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use thiserror::Error;

/// Maximum reference slots in VP9 and AV1 DPBs.
pub const NUM_REF_FRAMES: usize = 8;
/// Number of inter reference slots per frame in AV1 (`LAST`..`ALTREF`).
pub const AV1_REFS_PER_FRAME: usize = 7;
pub const AV1_TOTAL_REFS_PER_FRAME: usize = 8;
pub const AV1_MAX_SEGMENTS: usize = 8;
pub const AV1_SEG_LVL_MAX: usize = 8;
pub const AV1_MAX_TILE_COLS: usize = 64;
pub const AV1_MAX_TILE_ROWS: usize = 64;
pub const AV1_MAX_TILES: usize = 256;

const VP9_SYNC_CODE: u32 = 0x498342;
const VP9_FILTER_SWITCHABLE: u8 = 4;

const AV1_OBU_SEQUENCE_HEADER: u8 = 1;
const AV1_OBU_TEMPORAL_DELIMITER: u8 = 2;
const AV1_OBU_FRAME_HEADER: u8 = 3;
const AV1_OBU_TILE_GROUP: u8 = 4;
const AV1_OBU_METADATA: u8 = 5;
const AV1_OBU_FRAME: u8 = 6;
const AV1_OBU_REDUNDANT_FRAME_HEADER: u8 = 7;
const AV1_OBU_TILE_LIST: u8 = 8;
const AV1_OBU_PADDING: u8 = 15;

pub const AV1_FRAME_KEY: u8 = 0;
pub const AV1_FRAME_INTER: u8 = 1;
pub const AV1_FRAME_INTRA_ONLY: u8 = 2;
pub const AV1_FRAME_SWITCH: u8 = 3;

const AV1_PRIMARY_REF_NONE: u8 = 7;
const AV1_SELECT_SCREEN_CONTENT_TOOLS: u8 = 2;
const AV1_SELECT_INTEGER_MV: u8 = 2;
const AV1_SUPERRES_DENOM_MIN: u8 = 9;
const AV1_SUPERRES_NUM: u8 = 8;
const AV1_MAX_TILE_WIDTH: u32 = 4096;
const AV1_MAX_TILE_AREA: u32 = 4096 * 2304;
const AV1_INTERPOLATION_FILTER_SWITCHABLE: u8 = 4;

const AV1_RESTORE_NONE: u8 = 0;
const AV1_RESTORE_WIENER: u8 = 1;
const AV1_RESTORE_SGRPROJ: u8 = 2;
const AV1_RESTORE_SWITCHABLE: u8 = 3;

const AV1_TX_MODE_LARGEST: u32 = 1;
const AV1_TX_MODE_SELECT: u32 = 2;
const AV1_ONLY_4X4: u8 = 0;

pub const AV1_WARP_MODEL_IDENTITY: u8 = 0;
pub const AV1_WARP_MODEL_TRANSLATION: u8 = 1;
pub const AV1_WARP_MODEL_ROTZOOM: u8 = 2;
pub const AV1_WARP_MODEL_AFFINE: u8 = 3;

const AV1_WARPEDMODEL_PREC_BITS: i32 = 16;
const AV1_GM_ABS_ALPHA_BITS: u32 = 12;
const AV1_GM_ALPHA_PREC_BITS: u32 = 15;
const AV1_GM_ABS_TRANS_ONLY_BITS: u32 = 9;
const AV1_GM_TRANS_ONLY_PREC_BITS: u32 = 3;
const AV1_GM_ABS_TRANS_BITS: u32 = 12;
const AV1_GM_TRANS_PREC_BITS: u32 = 6;
const AV1_DIV_LUT_PREC_BITS: u16 = 14;
const AV1_DIV_LUT_BITS: u16 = 8;
const AV1_WARP_PARAM_REDUCE_BITS: u16 = 6;
const AV1_SEG_LVL_ALT_Q: usize = 0;

/// Exact lookup table copied from FFmpeg `ff_vp9_dc_qlookup[3][256]` (index 0 = 8-bit, 1 = 10-bit).
pub static VP9_DC_QLOOKUP: [[i16; 256]; 2] = [
    [
        4, 8, 8, 9, 10, 11, 12, 12, 13, 14, 15, 16, 17, 18, 19, 19,
        20, 21, 22, 23, 24, 25, 26, 26, 27, 28, 29, 30, 31, 32, 32, 33,
        34, 35, 36, 37, 38, 38, 39, 40, 41, 42, 43, 43, 44, 45, 46, 47,
        48, 48, 49, 50, 51, 52, 53, 53, 54, 55, 56, 57, 57, 58, 59, 60,
        61, 62, 62, 63, 64, 65, 66, 66, 67, 68, 69, 70, 70, 71, 72, 73,
        74, 74, 75, 76, 77, 78, 78, 79, 80, 81, 81, 82, 83, 84, 85, 85,
        87, 88, 90, 92, 93, 95, 96, 98, 99, 101, 102, 104, 105, 107, 108, 110,
        111, 113, 114, 116, 117, 118, 120, 121, 123, 125, 127, 129, 131, 134, 136, 138,
        140, 142, 144, 146, 148, 150, 152, 154, 156, 158, 161, 164, 166, 169, 172, 174,
        177, 180, 182, 185, 187, 190, 192, 195, 199, 202, 205, 208, 211, 214, 217, 220,
        223, 226, 230, 233, 237, 240, 243, 247, 250, 253, 257, 261, 265, 269, 272, 276,
        280, 284, 288, 292, 296, 300, 304, 309, 313, 317, 322, 326, 330, 335, 340, 344,
        349, 354, 359, 364, 369, 374, 379, 384, 389, 395, 400, 406, 411, 417, 423, 429,
        435, 441, 447, 454, 461, 467, 475, 482, 489, 497, 505, 513, 522, 530, 539, 549,
        559, 569, 579, 590, 602, 614, 626, 640, 654, 668, 684, 700, 717, 736, 755, 775,
        796, 819, 843, 869, 896, 925, 955, 988, 1022, 1058, 1098, 1139, 1184, 1232, 1282, 1336,
    ],
    [
        4, 9, 10, 13, 15, 17, 20, 22, 25, 28, 31, 34, 37, 40, 43, 47,
        50, 53, 57, 60, 64, 68, 71, 75, 78, 82, 86, 90, 93, 97, 101, 105,
        109, 113, 116, 120, 124, 128, 132, 136, 140, 143, 147, 151, 155, 159, 163, 166,
        170, 174, 178, 182, 185, 189, 193, 197, 200, 204, 208, 212, 215, 219, 223, 226,
        230, 233, 237, 241, 244, 248, 251, 255, 259, 262, 266, 269, 273, 276, 280, 283,
        287, 290, 293, 297, 300, 304, 307, 310, 314, 317, 321, 324, 327, 331, 334, 337,
        343, 350, 356, 362, 369, 375, 381, 387, 394, 400, 406, 412, 418, 424, 430, 436,
        442, 448, 454, 460, 466, 472, 478, 484, 490, 499, 507, 516, 525, 533, 542, 550,
        559, 567, 576, 584, 592, 601, 609, 617, 625, 634, 644, 655, 666, 676, 687, 698,
        708, 718, 729, 739, 749, 759, 770, 782, 795, 807, 819, 831, 844, 856, 868, 880,
        891, 906, 920, 933, 947, 961, 975, 988, 1001, 1015, 1030, 1045, 1061, 1076, 1090, 1105,
        1120, 1137, 1153, 1170, 1186, 1202, 1218, 1236, 1253, 1271, 1288, 1306, 1323, 1342, 1361, 1379,
        1398, 1416, 1436, 1456, 1476, 1496, 1516, 1537, 1559, 1580, 1601, 1624, 1647, 1670, 1692, 1717,
        1741, 1766, 1791, 1817, 1844, 1871, 1900, 1929, 1958, 1990, 2021, 2054, 2088, 2123, 2159, 2197,
        2236, 2276, 2319, 2363, 2410, 2458, 2508, 2561, 2616, 2675, 2737, 2802, 2871, 2944, 3020, 3102,
        3188, 3280, 3375, 3478, 3586, 3702, 3823, 3953, 4089, 4236, 4394, 4559, 4737, 4929, 5130, 5347,
    ],
];

/// Exact lookup table copied from FFmpeg `ff_vp9_ac_qlookup[3][256]` (index 0 = 8-bit, 1 = 10-bit).
pub static VP9_AC_QLOOKUP: [[i16; 256]; 2] = [
    [
        4, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22,
        23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38,
        39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54,
        55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70,
        71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86,
        87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102,
        104, 106, 108, 110, 112, 114, 116, 118, 120, 122, 124, 126, 128, 130, 132, 134,
        136, 138, 140, 142, 144, 146, 148, 150, 152, 155, 158, 161, 164, 167, 170, 173,
        176, 179, 182, 185, 188, 191, 194, 197, 200, 203, 207, 211, 215, 219, 223, 227,
        231, 235, 239, 243, 247, 251, 255, 260, 265, 270, 275, 280, 285, 290, 295, 300,
        305, 311, 317, 323, 329, 335, 341, 347, 353, 359, 366, 373, 380, 387, 394, 401,
        408, 416, 424, 432, 440, 448, 456, 465, 474, 483, 492, 501, 510, 520, 530, 540,
        550, 560, 571, 582, 593, 604, 615, 627, 639, 651, 663, 676, 689, 702, 715, 729,
        743, 757, 771, 786, 801, 816, 832, 848, 864, 881, 898, 915, 933, 951, 969, 988,
        1007, 1026, 1046, 1066, 1087, 1108, 1129, 1151, 1173, 1196, 1219, 1243, 1267, 1292, 1317, 1343,
        1369, 1396, 1423, 1451, 1479, 1508, 1537, 1567, 1597, 1628, 1660, 1692, 1725, 1759, 1793, 1828,
    ],
    [
        4, 9, 11, 13, 16, 18, 21, 24, 27, 30, 33, 37, 40, 44, 48, 51,
        55, 59, 63, 67, 71, 75, 79, 83, 88, 92, 96, 100, 105, 109, 114, 118,
        122, 127, 131, 136, 140, 145, 149, 154, 158, 163, 168, 172, 177, 181, 186, 190,
        195, 199, 204, 208, 213, 217, 222, 226, 231, 235, 240, 244, 249, 253, 258, 262,
        267, 271, 275, 280, 284, 289, 293, 297, 302, 306, 311, 315, 319, 324, 328, 332,
        337, 341, 345, 349, 354, 358, 362, 367, 371, 375, 379, 384, 388, 392, 396, 401,
        409, 417, 425, 433, 441, 449, 458, 466, 474, 482, 490, 498, 506, 514, 523, 531,
        539, 547, 555, 563, 571, 579, 588, 596, 604, 616, 628, 640, 652, 664, 676, 688,
        700, 713, 725, 737, 749, 761, 773, 785, 797, 809, 825, 841, 857, 873, 889, 905,
        922, 938, 954, 970, 986, 1002, 1018, 1038, 1058, 1078, 1098, 1118, 1138, 1158, 1178, 1198,
        1218, 1242, 1266, 1290, 1314, 1338, 1362, 1386, 1411, 1435, 1463, 1491, 1519, 1547, 1575, 1603,
        1631, 1663, 1695, 1727, 1759, 1791, 1823, 1859, 1895, 1931, 1967, 2003, 2039, 2079, 2119, 2159,
        2199, 2239, 2283, 2327, 2371, 2415, 2459, 2507, 2555, 2603, 2651, 2703, 2755, 2807, 2859, 2915,
        2971, 3027, 3083, 3143, 3203, 3263, 3327, 3391, 3455, 3523, 3591, 3659, 3731, 3803, 3876, 3952,
        4028, 4104, 4184, 4264, 4348, 4432, 4516, 4604, 4692, 4784, 4876, 4972, 5068, 5168, 5268, 5372,
        5476, 5584, 5692, 5804, 5916, 6032, 6148, 6268, 6388, 6512, 6640, 6768, 6900, 7036, 7172, 7312,
    ],
];

/// Exact 8-bit divisor lookup table from FFmpeg `libavcodec/av1dec.c` for global motion validation.
static AV1_DIV_LUT: [i16; 257] = [
    16384, 16320, 16257, 16194, 16132, 16070, 16009, 15948, 15888, 15828, 15768, 15709, 15650,
    15592, 15534, 15477, 15420, 15364, 15308, 15252, 15197, 15142, 15087, 15033, 14980, 14926,
    14873, 14821, 14769, 14717, 14665, 14614, 14564, 14513, 14463, 14413, 14364, 14315, 14266,
    14218, 14170, 14122, 14075, 14028, 13981, 13935, 13888, 13843, 13797, 13752, 13707, 13662,
    13618, 13574, 13530, 13487, 13443, 13400, 13358, 13315, 13273, 13231, 13190, 13148, 13107,
    13066, 13026, 12985, 12945, 12906, 12866, 12827, 12788, 12749, 12710, 12672, 12633, 12596,
    12558, 12520, 12483, 12446, 12409, 12373, 12336, 12300, 12264, 12228, 12193, 12157, 12122,
    12087, 12053, 12018, 11984, 11950, 11916, 11882, 11848, 11815, 11782, 11749, 11716, 11683,
    11651, 11619, 11586, 11555, 11523, 11491, 11460, 11429, 11398, 11367, 11336, 11305, 11275,
    11245, 11215, 11185, 11155, 11125, 11096, 11067, 11038, 11009, 10980, 10951, 10923, 10894,
    10866, 10838, 10810, 10782, 10755, 10727, 10700, 10673, 10645, 10618, 10592, 10565, 10538,
    10512, 10486, 10460, 10434, 10408, 10382, 10356, 10331, 10305, 10280, 10255, 10230, 10205,
    10180, 10156, 10131, 10107, 10082, 10058, 10034, 10010, 9986, 9963, 9939, 9916, 9892,
    9869, 9846, 9823, 9800, 9777, 9754, 9732, 9709, 9687, 9664, 9642, 9620, 9598,
    9576, 9554, 9533, 9511, 9489, 9468, 9447, 9425, 9404, 9383, 9362, 9341, 9321,
    9300, 9279, 9259, 9239, 9218, 9198, 9178, 9158, 9138, 9118, 9098, 9079, 9059,
    9039, 9020, 9001, 8981, 8962, 8943, 8924, 8905, 8886, 8867, 8849, 8830, 8812,
    8793, 8775, 8756, 8738, 8720, 8702, 8684, 8666, 8648, 8630, 8613, 8595, 8577,
    8560, 8542, 8525, 8508, 8490, 8473, 8456, 8439, 8422, 8405, 8389, 8372, 8355,
    8339, 8322, 8306, 8289, 8273, 8257, 8240, 8224, 8208, 8192,
];

#[derive(Debug, Error)]
pub enum BitstreamError {
    #[error("unexpected end of bitstream")]
    UnexpectedEof,
    #[error("invalid bitstream syntax: {0}")]
    InvalidSyntax(&'static str),
    #[error("missing reference frame slot {0}")]
    MissingReference(u8),
    #[error("unsupported codec feature: {0}")]
    UnsupportedFeature(&'static str),
}

pub struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    pub fn bits_read(&self) -> usize {
        self.bit_pos
    }

    pub fn bits_left(&self) -> usize {
        self.data.len().saturating_mul(8).saturating_sub(self.bit_pos)
    }

    pub fn byte_offset(&self) -> usize {
        self.bit_pos / 8
    }

    pub fn byte_alignment(&mut self) -> Result<(), BitstreamError> {
        let rem = self.bit_pos % 8;
        if rem != 0 {
            let skip = 8 - rem;
            if self.bits_left() < skip {
                return Err(BitstreamError::UnexpectedEof);
            }
            self.bit_pos += skip;
        }
        Ok(())
    }

    pub fn read_bit(&mut self) -> Result<u8, BitstreamError> {
        if self.bits_left() < 1 {
            return Err(BitstreamError::UnexpectedEof);
        }
        let byte = self.data[self.bit_pos >> 3];
        let shift = 7 - (self.bit_pos & 7);
        self.bit_pos += 1;
        Ok((byte >> shift) & 1)
    }

    pub fn read_bool(&mut self) -> Result<bool, BitstreamError> {
        Ok(self.read_bit()? != 0)
    }

    pub fn read_bits(&mut self, n: u8) -> Result<u32, BitstreamError> {
        Ok(self.read_bits64(n)? as u32)
    }

    pub fn read_bits64(&mut self, n: u8) -> Result<u64, BitstreamError> {
        if n == 0 {
            return Ok(0);
        }
        if n > 64 {
            return Err(BitstreamError::InvalidSyntax("bit read > 64"));
        }
        if self.bits_left() < n as usize {
            return Err(BitstreamError::UnexpectedEof);
        }
        let mut val = 0u64;
        for _ in 0..n {
            let byte = self.data[self.bit_pos >> 3];
            let shift = 7 - (self.bit_pos & 7);
            self.bit_pos += 1;
            val = (val << 1) | ((byte >> shift) & 1) as u64;
        }
        Ok(val)
    }

    pub fn skip_bits(&mut self, n: usize) -> Result<(), BitstreamError> {
        if self.bits_left() < n {
            return Err(BitstreamError::UnexpectedEof);
        }
        self.bit_pos += n;
        Ok(())
    }

    /// VP9 sign-magnitude signed value (`n` magnitude bits followed by 1 sign bit).
    pub fn read_sbits_inv(&mut self, n: u8) -> Result<i32, BitstreamError> {
        let mag = self.read_bits(n)? as i32;
        if self.read_bool()? {
            Ok(-mag)
        } else {
            Ok(mag)
        }
    }

    /// AV1 two's complement signed `su(n)` (`1 <= n <= 32`).
    pub fn read_su(&mut self, n: u8) -> Result<i32, BitstreamError> {
        if n == 0 || n > 32 {
            return Err(BitstreamError::InvalidSyntax("su(n) width out of range"));
        }
        let v = self.read_bits64(n)? as i64;
        let sign_mask = 1i64 << (n - 1);
        if (v & sign_mask) != 0 {
            Ok((v - (1i64 << n)) as i32)
        } else {
            Ok(v as i32)
        }
    }

    /// AV1 unsigned variable-length code `uvlc()`.
    pub fn read_uvlc(&mut self) -> Result<u32, BitstreamError> {
        let mut leading_zeros = 0u32;
        while leading_zeros < 32 {
            if self.read_bool()? {
                break;
            }
            leading_zeros += 1;
        }
        if leading_zeros >= 32 {
            return Ok(u32::MAX);
        }
        let read_val = self.read_bits(leading_zeros as u8)?;
        Ok(read_val + (1u32 << leading_zeros) - 1)
    }

    /// AV1 non-symmetric coding `ns(n)`.
    pub fn read_ns(&mut self, n: u32) -> Result<u32, BitstreamError> {
        if n == 0 {
            return Err(BitstreamError::InvalidSyntax("ns(0)"));
        }
        if n == 1 {
            return Ok(0);
        }
        let w = 32 - n.leading_zeros();
        let m = (1u32 << w) - n;
        let v = self.read_bits((w - 1) as u8)?;
        if v < m {
            Ok(v)
        } else {
            let extra = self.read_bit()? as u32;
            Ok((v << 1) - m + extra)
        }
    }

    /// AV1 bounded unary increment `read_increment(min, max)`.
    pub fn read_increment(&mut self, min: u32, max: u32) -> Result<u32, BitstreamError> {
        let mut value = min;
        while value < max {
            if self.read_bool()? {
                value += 1;
            } else {
                break;
            }
        }
        Ok(value)
    }

    /// AV1 `decode_subexp(num_syms)`.
    pub fn read_subexp(&mut self, num_syms: u32) -> Result<u32, BitstreamError> {
        let mut i = 0u32;
        let mut mk = 0u32;
        loop {
            let b2 = if i != 0 { i + 2 } else { 3 };
            let a = 1u32 << b2;
            if num_syms <= mk.saturating_add(3 * a) {
                return Ok(self.read_ns(num_syms - mk)? + mk);
            }
            if self.read_bool()? {
                i += 1;
                mk += a;
            } else {
                return Ok(self.read_bits(b2 as u8)? + mk);
            }
        }
    }
}

#[inline]
fn clip_u8(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

#[inline]
fn clip_u6(v: i32) -> u8 {
    v.clamp(0, 63) as u8
}

/// Splits a VP9 packet into its component subframe slices per VP9 Annex B superframes.
pub fn split_vp9_superframe(data: &[u8]) -> Result<Vec<&[u8]>, BitstreamError> {
    if data.is_empty() {
        return Err(BitstreamError::UnexpectedEof);
    }
    let marker = *data.last().unwrap();
    if (marker & 0xe0) == 0xc0 {
        let length_size = 1 + ((marker >> 3) & 0x3) as usize;
        let nb_frames = 1 + (marker & 0x7) as usize;
        let idx_size = 2 + nb_frames * length_size;
        if data.len() >= idx_size && data[data.len() - idx_size] == marker {
            let payload_len = data.len() - idx_size;
            let idx_start = data.len() - idx_size + 1;
            let mut sizes = Vec::with_capacity(nb_frames);
            let mut total = 0usize;
            for i in 0..nb_frames {
                let off = idx_start + i * length_size;
                let mut fsize = 0usize;
                for j in 0..length_size {
                    fsize |= (data[off + j] as usize) << (j * 8);
                }
                total = total
                    .checked_add(fsize)
                    .ok_or(BitstreamError::InvalidSyntax("superframe overflow"))?;
                if fsize == 0 || total > payload_len {
                    return Err(BitstreamError::InvalidSyntax("invalid superframe size"));
                }
                sizes.push(fsize);
            }
            let mut out = Vec::with_capacity(nb_frames);
            let mut offset = 0usize;
            for fsize in sizes {
                out.push(&data[offset..offset + fsize]);
                offset += fsize;
            }
            return Ok(out);
        }
    }
    Ok(vec![data])
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Vp9SegFeat {
    pub q_enabled: bool,
    pub q_val: i16,
    pub lf_enabled: bool,
    pub lf_val: i16,
    pub ref_enabled: bool,
    pub ref_val: u8,
    pub skip_enabled: bool,
    pub qmul: [[i16; 2]; 2],
    pub lflvl: [[u8; 2]; 4],
}

#[derive(Clone, Debug)]
pub struct Vp9FrameHeader {
    pub profile: u8,
    pub width: u32,
    pub height: u32,
    pub bit_depth: u8,
    pub subsampling_x: u8,
    pub subsampling_y: u8,
    pub color_range_full: bool,
    pub color_space: u8,
    pub keyframe: bool,
    pub invisible: bool,
    pub errorres: bool,
    pub intraonly: bool,
    pub resetctx: u8,
    pub refreshctx: bool,
    pub parallelmode: bool,
    pub framectxid: u8,
    pub highprecisionmvs: bool,
    pub use_last_frame_mvs: bool,
    /// Raw filter mode before `^(filtermode <= 1)` VAAPI/DXVA swap (4 = switchable).
    pub filtermode: u8,
    pub refreshrefmask: u8,
    pub refidx: [u8; 3],
    pub signbias: [u8; 3],
    pub lf_level: u8,
    pub lf_sharpness: u8,
    pub lf_delta_enabled: bool,
    pub lf_delta_updated: bool,
    pub lf_delta_ref: [i8; 4],
    pub lf_delta_mode: [i8; 2],
    pub yac_qi: u8,
    pub ydc_qdelta: i8,
    pub uvdc_qdelta: i8,
    pub uvac_qdelta: i8,
    pub lossless: bool,
    pub seg_enabled: bool,
    pub seg_update_map: bool,
    pub seg_temporal: bool,
    pub seg_absolute_vals: bool,
    pub seg_prob: [u8; 7],
    pub seg_pred_prob: [u8; 3],
    pub seg_feat: [Vp9SegFeat; 8],
    pub log2_tile_cols: u8,
    pub log2_tile_rows: u8,
    pub compressed_header_size: u16,
    pub uncompressed_header_size: u32,
    pub ref_widths: [u32; NUM_REF_FRAMES],
    pub ref_heights: [u32; NUM_REF_FRAMES],
}

pub enum Vp9FrameAction<'a> {
    ShowExisting { ref_slot: u8 },
    DecodeFrame {
        header: Vp9FrameHeader,
        slice_data: &'a [u8],
    },
}

#[derive(Clone, Default)]
struct Vp9RefInfo {
    valid: bool,
    width: u32,
    height: u32,
}

pub struct Vp9Parser {
    last_keyframe: bool,
    last_invisible: bool,
    prev_width: u32,
    prev_height: u32,
    has_prev_frame: bool,
    last_profile: u8,
    last_bit_depth: u8,
    last_subsampling_x: u8,
    last_subsampling_y: u8,
    last_color_range_full: bool,
    last_color_space: u8,
    lf_delta_ref: [i8; 4],
    lf_delta_mode: [i8; 2],
    seg_prob: [u8; 7],
    seg_pred_prob: [u8; 3],
    seg_feat: [Vp9SegFeat; 8],
    refs: [Vp9RefInfo; NUM_REF_FRAMES],
}

impl Vp9Parser {
    pub fn new() -> Self {
        Self {
            last_keyframe: false,
            last_invisible: true,
            prev_width: 0,
            prev_height: 0,
            has_prev_frame: false,
            last_profile: 0,
            last_bit_depth: 8,
            last_subsampling_x: 1,
            last_subsampling_y: 1,
            last_color_range_full: false,
            last_color_space: 0,
            lf_delta_ref: [1, 0, -1, -1],
            lf_delta_mode: [0, 0],
            seg_prob: [255; 7],
            seg_pred_prob: [255; 3],
            seg_feat: [Vp9SegFeat::default(); 8],
            refs: Default::default(),
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    fn read_colorspace(&mut self, br: &mut BitReader, profile: u8) -> Result<(), BitstreamError> {
        let bpp = if profile <= 1 {
            8
        } else {
            let ten_or_twelve = br.read_bit()?;
            if ten_or_twelve != 0 {
                return Err(BitstreamError::UnsupportedFeature("12-bit VP9"));
            }
            10
        };
        let cs = br.read_bits(3)? as u8;
        self.last_bit_depth = bpp;
        self.last_color_space = cs;
        if cs == 7 {
            // RGB
            if (profile & 1) == 0 {
                return Err(BitstreamError::InvalidSyntax("RGB in even VP9 profile"));
            }
            if br.read_bool()? {
                return Err(BitstreamError::InvalidSyntax("VP9 RGB reserved bit set"));
            }
            self.last_subsampling_x = 0;
            self.last_subsampling_y = 0;
            self.last_color_range_full = true;
            return Err(BitstreamError::UnsupportedFeature("RGB VP9"));
        }

        self.last_color_range_full = br.read_bool()?;
        if (profile & 1) != 0 {
            self.last_subsampling_x = br.read_bit()?;
            self.last_subsampling_y = br.read_bit()?;
            if self.last_subsampling_x == 1 && self.last_subsampling_y == 1 && bpp == 8 {
                return Err(BitstreamError::InvalidSyntax("YUV420 in profile 1"));
            }
            if br.read_bool()? {
                return Err(BitstreamError::InvalidSyntax("VP9 color reserved bit set"));
            }
            if self.last_subsampling_x != 1 || self.last_subsampling_y != 1 {
                return Err(BitstreamError::UnsupportedFeature("non-4:2:0 VP9"));
            }
        } else {
            self.last_subsampling_x = 1;
            self.last_subsampling_y = 1;
        }
        Ok(())
    }

    pub fn parse_packet<'a>(
        &mut self,
        packet: &'a [u8],
    ) -> Result<Vec<Vp9FrameAction<'a>>, BitstreamError> {
        let subframes = split_vp9_superframe(packet)?;
        let mut results = Vec::with_capacity(subframes.len());
        for subframe in subframes {
            results.push(self.parse_single_frame(subframe)?);
        }
        Ok(results)
    }

    pub fn parse_subframe<'a>(
        &mut self,
        data: &'a [u8],
    ) -> Result<Vp9FrameAction<'a>, BitstreamError> {
        self.parse_single_frame(data)
    }

    fn parse_single_frame<'a>(
        &mut self,
        data: &'a [u8],
    ) -> Result<Vp9FrameAction<'a>, BitstreamError> {
        let mut br = BitReader::new(data);
        if br.read_bits(2)? != 0x2 {
            return Err(BitstreamError::InvalidSyntax("VP9 frame marker"));
        }
        let mut profile = br.read_bit()?;
        profile |= br.read_bit()? << 1;
        if profile == 3 {
            profile += br.read_bit()?;
        }
        if profile > 3 {
            return Err(BitstreamError::UnsupportedFeature("VP9 profile > 3"));
        }
        self.last_profile = profile;

        if br.read_bool()? {
            let slot = br.read_bits(3)? as u8;
            if !self.refs[slot as usize].valid {
                return Err(BitstreamError::MissingReference(slot));
            }
            return Ok(Vp9FrameAction::ShowExisting { ref_slot: slot });
        }

        let keyframe = !br.read_bool()?;
        let invisible = !br.read_bool()?;
        let errorres = br.read_bool()?;
        let mut use_last_frame_mvs = !errorres && !self.last_invisible;

        let mut intraonly = false;
        let mut resetctx = 0u8;
        let refreshrefmask: u8;
        let mut refidx = [0u8; 3];
        let mut signbias = [0u8; 3];
        let w: u32;
        let h: u32;
        let mut highprecisionmvs = false;
        let mut filtermode = 0u8;

        if keyframe {
            if br.read_bits(24)? != VP9_SYNC_CODE {
                return Err(BitstreamError::InvalidSyntax("VP9 keyframe sync code"));
            }
            self.read_colorspace(&mut br, profile)?;
            refreshrefmask = 0xff;
            w = br.read_bits(16)? + 1;
            h = br.read_bits(16)? + 1;
            if br.read_bool()? {
                br.skip_bits(32)?;
            }
            use_last_frame_mvs = false;
        } else {
            intraonly = if invisible { br.read_bool()? } else { false };
            resetctx = if errorres { 0 } else { br.read_bits(2)? as u8 };
            if intraonly {
                if br.read_bits(24)? != VP9_SYNC_CODE {
                    return Err(BitstreamError::InvalidSyntax("VP9 intraonly sync code"));
                }
                if profile >= 1 {
                    self.read_colorspace(&mut br, profile)?;
                } else {
                    self.last_bit_depth = 8;
                    self.last_subsampling_x = 1;
                    self.last_subsampling_y = 1;
                    self.last_color_space = 1;
                    self.last_color_range_full = false;
                }
                refreshrefmask = br.read_bits(8)? as u8;
                w = br.read_bits(16)? + 1;
                h = br.read_bits(16)? + 1;
                if br.read_bool()? {
                    br.skip_bits(32)?;
                }
                use_last_frame_mvs = false;
            } else {
                refreshrefmask = br.read_bits(8)? as u8;
                for i in 0..3 {
                    refidx[i] = br.read_bits(3)? as u8;
                    signbias[i] = if br.read_bool()? && !errorres { 1 } else { 0 };
                    if !self.refs[refidx[i] as usize].valid {
                        return Err(BitstreamError::MissingReference(refidx[i]));
                    }
                }
                if br.read_bool()? {
                    w = self.refs[refidx[0] as usize].width;
                    h = self.refs[refidx[0] as usize].height;
                } else if br.read_bool()? {
                    w = self.refs[refidx[1] as usize].width;
                    h = self.refs[refidx[1] as usize].height;
                } else if br.read_bool()? {
                    w = self.refs[refidx[2] as usize].width;
                    h = self.refs[refidx[2] as usize].height;
                } else {
                    w = br.read_bits(16)? + 1;
                    h = br.read_bits(16)? + 1;
                }
                use_last_frame_mvs &=
                    self.has_prev_frame && self.prev_width == w && self.prev_height == h;
                if br.read_bool()? {
                    br.skip_bits(32)?;
                }
                highprecisionmvs = br.read_bool()?;
                filtermode = if br.read_bool()? {
                    VP9_FILTER_SWITCHABLE
                } else {
                    br.read_bits(2)? as u8
                };
            }
        }

        let refreshctx = if errorres { false } else { br.read_bool()? };
        let parallelmode = if errorres { true } else { br.read_bool()? };
        let mut framectxid = br.read_bits(2)? as u8;
        if keyframe || intraonly {
            framectxid = 0;
        }

        if keyframe || errorres || intraonly {
            self.lf_delta_ref = [1, 0, -1, -1];
            self.lf_delta_mode = [0, 0];
            self.seg_feat = [Vp9SegFeat::default(); 8];
        }

        let lf_level = br.read_bits(6)? as u8;
        let lf_sharpness = br.read_bits(3)? as u8;
        let lf_delta_enabled = br.read_bool()?;
        let mut lf_delta_updated = false;
        if lf_delta_enabled {
            lf_delta_updated = br.read_bool()?;
            if lf_delta_updated {
                for i in 0..4 {
                    if br.read_bool()? {
                        self.lf_delta_ref[i] = br.read_sbits_inv(6)? as i8;
                    }
                }
                for i in 0..2 {
                    if br.read_bool()? {
                        self.lf_delta_mode[i] = br.read_sbits_inv(6)? as i8;
                    }
                }
            }
        }

        let yac_qi = br.read_bits(8)? as u8;
        let ydc_qdelta = if br.read_bool()? {
            br.read_sbits_inv(4)? as i8
        } else {
            0
        };
        let uvdc_qdelta = if br.read_bool()? {
            br.read_sbits_inv(4)? as i8
        } else {
            0
        };
        let uvac_qdelta = if br.read_bool()? {
            br.read_sbits_inv(4)? as i8
        } else {
            0
        };
        let lossless = yac_qi == 0 && ydc_qdelta == 0 && uvdc_qdelta == 0 && uvac_qdelta == 0;

        let seg_enabled = br.read_bool()?;
        let mut seg_update_map = false;
        let mut seg_temporal = false;
        let mut seg_absolute_vals = false;
        if seg_enabled {
            seg_update_map = br.read_bool()?;
            if seg_update_map {
                for i in 0..7 {
                    self.seg_prob[i] = if br.read_bool()? {
                        br.read_bits(8)? as u8
                    } else {
                        255
                    };
                }
                seg_temporal = br.read_bool()?;
                if seg_temporal {
                    for i in 0..3 {
                        self.seg_pred_prob[i] = if br.read_bool()? {
                            br.read_bits(8)? as u8
                        } else {
                            255
                        };
                    }
                }
            }
            if br.read_bool()? {
                seg_absolute_vals = br.read_bool()?;
                for i in 0..8 {
                    self.seg_feat[i].q_enabled = br.read_bool()?;
                    if self.seg_feat[i].q_enabled {
                        self.seg_feat[i].q_val = br.read_sbits_inv(8)? as i16;
                    }
                    self.seg_feat[i].lf_enabled = br.read_bool()?;
                    if self.seg_feat[i].lf_enabled {
                        self.seg_feat[i].lf_val = br.read_sbits_inv(6)? as i16;
                    }
                    self.seg_feat[i].ref_enabled = br.read_bool()?;
                    if self.seg_feat[i].ref_enabled {
                        self.seg_feat[i].ref_val = br.read_bits(2)? as u8;
                    }
                    self.seg_feat[i].skip_enabled = br.read_bool()?;
                }
            }
        }

        let bpp_idx = if self.last_bit_depth == 10 { 1 } else { 0 };
        let seg_count = if seg_enabled { 8 } else { 1 };
        let sh = if lf_level >= 32 { 1 } else { 0 };
        for i in 0..seg_count {
            let qyac_base = if seg_enabled && self.seg_feat[i].q_enabled {
                if seg_absolute_vals {
                    self.seg_feat[i].q_val as i32
                } else {
                    yac_qi as i32 + self.seg_feat[i].q_val as i32
                }
            } else {
                yac_qi as i32
            };
            let qydc = clip_u8(qyac_base + ydc_qdelta as i32) as usize;
            let quvdc = clip_u8(qyac_base + uvdc_qdelta as i32) as usize;
            let quvac = clip_u8(qyac_base + uvac_qdelta as i32) as usize;
            let qyac = clip_u8(qyac_base) as usize;

            self.seg_feat[i].qmul[0][0] = VP9_DC_QLOOKUP[bpp_idx][qydc];
            self.seg_feat[i].qmul[0][1] = VP9_AC_QLOOKUP[bpp_idx][qyac];
            self.seg_feat[i].qmul[1][0] = VP9_DC_QLOOKUP[bpp_idx][quvdc];
            self.seg_feat[i].qmul[1][1] = VP9_AC_QLOOKUP[bpp_idx][quvac];

            let lflvl = if seg_enabled && self.seg_feat[i].lf_enabled {
                if seg_absolute_vals {
                    clip_u6(self.seg_feat[i].lf_val as i32) as i32
                } else {
                    clip_u6(lf_level as i32 + self.seg_feat[i].lf_val as i32) as i32
                }
            } else {
                lf_level as i32
            };

            if lf_delta_enabled {
                let d0 = clip_u6(lflvl + ((self.lf_delta_ref[0] as i32) << sh));
                self.seg_feat[i].lflvl[0][0] = d0;
                self.seg_feat[i].lflvl[0][1] = d0;
                for j in 1..4 {
                    self.seg_feat[i].lflvl[j][0] = clip_u6(
                        lflvl + (((self.lf_delta_ref[j] as i32) + (self.lf_delta_mode[0] as i32)) << sh),
                    );
                    self.seg_feat[i].lflvl[j][1] = clip_u6(
                        lflvl + (((self.lf_delta_ref[j] as i32) + (self.lf_delta_mode[1] as i32)) << sh),
                    );
                }
            } else {
                self.seg_feat[i].lflvl = [[lflvl as u8; 2]; 4];
            }
        }

        let sb_cols = (w + 63) >> 6;
        let mut log2_tile_cols = 0u8;
        while sb_cols > (64 << log2_tile_cols) {
            log2_tile_cols += 1;
        }
        let mut max_log2 = 0u8;
        while (sb_cols >> max_log2) >= 4 {
            max_log2 += 1;
        }
        max_log2 = max_log2.saturating_sub(1);
        while max_log2 > log2_tile_cols {
            if br.read_bool()? {
                log2_tile_cols += 1;
            } else {
                break;
            }
        }
        let log2_tile_rows = if br.read_bool()? {
            if br.read_bool()? { 2 } else { 1 }
        } else {
            0
        };

        let compressed_header_size = br.read_bits(16)? as u16;
        let uncompressed_header_size = ((br.bits_read() + 7) / 8) as u32;
        if (uncompressed_header_size as usize) + (compressed_header_size as usize) > data.len() {
            return Err(BitstreamError::InvalidSyntax("VP9 compressed header truncated"));
        }

        let mut ref_widths = [0u32; NUM_REF_FRAMES];
        let mut ref_heights = [0u32; NUM_REF_FRAMES];
        for i in 0..NUM_REF_FRAMES {
            ref_widths[i] = self.refs[i].width;
            ref_heights[i] = self.refs[i].height;
        }

        let header = Vp9FrameHeader {
            profile,
            width: w,
            height: h,
            bit_depth: self.last_bit_depth,
            subsampling_x: self.last_subsampling_x,
            subsampling_y: self.last_subsampling_y,
            color_range_full: self.last_color_range_full,
            color_space: self.last_color_space,
            keyframe,
            invisible,
            errorres,
            intraonly,
            resetctx,
            refreshctx,
            parallelmode,
            framectxid,
            highprecisionmvs,
            use_last_frame_mvs,
            filtermode,
            refreshrefmask,
            refidx,
            signbias,
            lf_level,
            lf_sharpness,
            lf_delta_enabled,
            lf_delta_updated,
            lf_delta_ref: self.lf_delta_ref,
            lf_delta_mode: self.lf_delta_mode,
            yac_qi,
            ydc_qdelta,
            uvdc_qdelta,
            uvac_qdelta,
            lossless,
            seg_enabled,
            seg_update_map,
            seg_temporal,
            seg_absolute_vals,
            seg_prob: self.seg_prob,
            seg_pred_prob: self.seg_pred_prob,
            seg_feat: self.seg_feat,
            log2_tile_cols,
            log2_tile_rows,
            compressed_header_size,
            uncompressed_header_size,
            ref_widths,
            ref_heights,
        };

        self.last_keyframe = keyframe;
        self.last_invisible = invisible;
        self.prev_width = w;
        self.prev_height = h;
        self.has_prev_frame = true;

        for i in 0..NUM_REF_FRAMES {
            if (refreshrefmask & (1 << i)) != 0 {
                self.refs[i] = Vp9RefInfo {
                    valid: true,
                    width: w,
                    height: h,
                };
            }
        }

        Ok(Vp9FrameAction::DecodeFrame {
            header,
            slice_data: data,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Av1ColorConfig {
    pub high_bitdepth: bool,
    pub twelve_bit: bool,
    pub mono_chrome: bool,
    pub color_description_present: bool,
    pub color_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coefficients: u8,
    pub color_range: bool,
    pub subsampling_x: u8,
    pub subsampling_y: u8,
    pub chroma_sample_position: u8,
    pub separate_uv_delta_q: bool,
}

#[derive(Clone, Debug)]
pub struct Av1SequenceHeader {
    pub seq_profile: u8,
    pub still_picture: bool,
    pub reduced_still_picture_header: bool,
    pub timing_info_present_flag: bool,
    pub equal_picture_interval: bool,
    pub decoder_model_info_present_flag: bool,
    pub buffer_delay_length_minus_1: u8,
    pub buffer_removal_time_length_minus_1: u8,
    pub frame_presentation_time_length_minus_1: u8,
    pub operating_points_cnt_minus_1: u8,
    pub operating_point_idc: [u16; 32],
    pub decoder_model_present_for_this_op: [bool; 32],
    pub frame_width_bits_minus_1: u8,
    pub frame_height_bits_minus_1: u8,
    pub max_frame_width_minus_1: u16,
    pub max_frame_height_minus_1: u16,
    pub frame_id_numbers_present_flag: bool,
    pub delta_frame_id_length_minus_2: u8,
    pub additional_frame_id_length_minus_1: u8,
    pub use_128x128_superblock: bool,
    pub enable_filter_intra: bool,
    pub enable_intra_edge_filter: bool,
    pub enable_interintra_compound: bool,
    pub enable_masked_compound: bool,
    pub enable_warped_motion: bool,
    pub enable_dual_filter: bool,
    pub enable_order_hint: bool,
    pub enable_jnt_comp: bool,
    pub enable_ref_frame_mvs: bool,
    pub seq_force_screen_content_tools: u8,
    pub seq_force_integer_mv: u8,
    pub order_hint_bits_minus_1: u8,
    pub enable_superres: bool,
    pub enable_cdef: bool,
    pub enable_restoration: bool,
    pub color_config: Av1ColorConfig,
    pub film_grain_params_present: bool,
    pub bit_depth: u8,
    pub num_planes: u8,
}

#[derive(Clone, Debug)]
pub struct Av1FilmGrainParams {
    pub apply_grain: bool,
    pub update_grain: bool,
    pub film_grain_params_ref_idx: u8,
    pub grain_seed: u16,
    pub num_y_points: u8,
    pub point_y_value: [u8; 14],
    pub point_y_scaling: [u8; 14],
    pub chroma_scaling_from_luma: bool,
    pub num_cb_points: u8,
    pub point_cb_value: [u8; 10],
    pub point_cb_scaling: [u8; 10],
    pub num_cr_points: u8,
    pub point_cr_value: [u8; 10],
    pub point_cr_scaling: [u8; 10],
    pub grain_scaling_minus_8: u8,
    pub ar_coeff_lag: u8,
    pub ar_coeffs_y_plus_128: [u8; 24],
    pub ar_coeffs_cb_plus_128: [u8; 25],
    pub ar_coeffs_cr_plus_128: [u8; 25],
    pub ar_coeff_shift_minus_6: u8,
    pub grain_scale_shift: u8,
    pub cb_mult: u8,
    pub cb_luma_mult: u8,
    pub cb_offset: u16,
    pub cr_mult: u8,
    pub cr_luma_mult: u8,
    pub cr_offset: u16,
    pub overlap_flag: bool,
    pub clip_to_restricted_range: bool,
}

impl Default for Av1FilmGrainParams {
    fn default() -> Self {
        Self {
            apply_grain: false,
            update_grain: false,
            film_grain_params_ref_idx: 0,
            grain_seed: 0,
            num_y_points: 0,
            point_y_value: [0; 14],
            point_y_scaling: [0; 14],
            chroma_scaling_from_luma: false,
            num_cb_points: 0,
            point_cb_value: [0; 10],
            point_cb_scaling: [0; 10],
            num_cr_points: 0,
            point_cr_value: [0; 10],
            point_cr_scaling: [0; 10],
            grain_scaling_minus_8: 0,
            ar_coeff_lag: 0,
            ar_coeffs_y_plus_128: [128; 24],
            ar_coeffs_cb_plus_128: [128; 25],
            ar_coeffs_cr_plus_128: [128; 25],
            ar_coeff_shift_minus_6: 0,
            grain_scale_shift: 0,
            cb_mult: 0,
            cb_luma_mult: 0,
            cb_offset: 0,
            cr_mult: 0,
            cr_luma_mult: 0,
            cr_offset: 0,
            overlap_flag: false,
            clip_to_restricted_range: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Av1TileEntry {
    pub offset: u32,
    pub size: u32,
    pub row: u16,
    pub column: u16,
}

#[derive(Clone, Debug)]
pub struct Av1FrameHeader {
    pub frame_type: u8,
    pub show_frame: bool,
    pub showable_frame: bool,
    pub error_resilient_mode: bool,
    pub disable_cdf_update: bool,
    pub allow_screen_content_tools: u8,
    pub force_integer_mv: u8,
    pub current_frame_id: u32,
    pub frame_size_override_flag: bool,
    pub order_hint: u32,
    pub primary_ref_frame: u8,
    pub refresh_frame_flags: u8,
    pub ref_frame_idx: [u8; AV1_REFS_PER_FRAME],
    pub upscaled_width: u32,
    pub frame_width: u32,
    pub frame_height: u32,
    pub render_width: u32,
    pub render_height: u32,
    pub use_superres: bool,
    pub coded_denom: u8,
    pub allow_intrabc: bool,
    pub allow_high_precision_mv: bool,
    pub interpolation_filter: u8,
    pub is_motion_mode_switchable: bool,
    pub use_ref_frame_mvs: bool,
    pub disable_frame_end_update_cdf: bool,
    pub uniform_tile_spacing_flag: bool,
    pub tile_cols: u16,
    pub tile_rows: u16,
    pub tile_cols_log2: u8,
    pub tile_rows_log2: u8,
    pub width_in_sbs_minus_1: [u16; AV1_MAX_TILE_COLS],
    pub height_in_sbs_minus_1: [u16; AV1_MAX_TILE_ROWS],
    pub context_update_tile_id: u16,
    pub tile_size_bytes_minus1: u8,
    pub base_q_idx: u8,
    pub delta_q_y_dc: i8,
    pub delta_q_u_dc: i8,
    pub delta_q_u_ac: i8,
    pub delta_q_v_dc: i8,
    pub delta_q_v_ac: i8,
    pub using_qmatrix: bool,
    pub qm_y: u8,
    pub qm_u: u8,
    pub qm_v: u8,
    pub segmentation_enabled: bool,
    pub segmentation_update_map: bool,
    pub segmentation_temporal_update: bool,
    pub segmentation_update_data: bool,
    pub feature_enabled: [[bool; AV1_SEG_LVL_MAX]; AV1_MAX_SEGMENTS],
    pub feature_value: [[i16; AV1_SEG_LVL_MAX]; AV1_MAX_SEGMENTS],
    pub delta_q_present: bool,
    pub delta_q_res: u8,
    pub delta_lf_present: bool,
    pub delta_lf_res: u8,
    pub delta_lf_multi: bool,
    pub loop_filter_level: [u8; 4],
    pub loop_filter_sharpness: u8,
    pub loop_filter_delta_enabled: bool,
    pub loop_filter_delta_update: bool,
    pub loop_filter_ref_deltas: [i8; AV1_TOTAL_REFS_PER_FRAME],
    pub loop_filter_mode_deltas: [i8; 2],
    pub cdef_damping_minus_3: u8,
    pub cdef_bits: u8,
    pub cdef_y_pri_strength: [u8; 8],
    pub cdef_y_sec_strength: [u8; 8],
    pub cdef_uv_pri_strength: [u8; 8],
    pub cdef_uv_sec_strength: [u8; 8],
    pub lr_type: [u8; 3],
    pub lr_unit_shift: u8,
    pub lr_uv_shift: u8,
    pub tx_mode: u8,
    pub reference_select: bool,
    pub skip_mode_present: bool,
    pub allow_warped_motion: bool,
    pub reduced_tx_set: bool,
    pub gm_type: [u8; AV1_TOTAL_REFS_PER_FRAME],
    pub gm_params: [[i32; 6]; AV1_TOTAL_REFS_PER_FRAME],
    pub gm_invalid: [bool; AV1_TOTAL_REFS_PER_FRAME],
    pub film_grain: Av1FilmGrainParams,
    pub ref_widths: [u32; NUM_REF_FRAMES],
    pub ref_heights: [u32; NUM_REF_FRAMES],
    pub ref_valid: [bool; NUM_REF_FRAMES],
}

#[derive(Clone, Debug)]
struct Av1RefState {
    valid: bool,
    frame_id: u32,
    upscaled_width: u32,
    frame_width: u32,
    frame_height: u32,
    render_width: u32,
    render_height: u32,
    frame_type: u8,
    order_hint: u32,
    loop_filter_ref_deltas: [i8; AV1_TOTAL_REFS_PER_FRAME],
    loop_filter_mode_deltas: [i8; 2],
    feature_enabled: [[bool; AV1_SEG_LVL_MAX]; AV1_MAX_SEGMENTS],
    feature_value: [[i16; AV1_SEG_LVL_MAX]; AV1_MAX_SEGMENTS],
    gm_params: [[i32; 6]; AV1_TOTAL_REFS_PER_FRAME],
    film_grain: Av1FilmGrainParams,
}

impl Default for Av1RefState {
    fn default() -> Self {
        let mut gm_params = [[0i32; 6]; AV1_TOTAL_REFS_PER_FRAME];
        for r in 0..AV1_TOTAL_REFS_PER_FRAME {
            gm_params[r][2] = 1 << AV1_WARPEDMODEL_PREC_BITS;
            gm_params[r][5] = 1 << AV1_WARPEDMODEL_PREC_BITS;
        }
        Self {
            valid: false,
            frame_id: 0,
            upscaled_width: 0,
            frame_width: 0,
            frame_height: 0,
            render_width: 0,
            render_height: 0,
            frame_type: 0,
            order_hint: 0,
            loop_filter_ref_deltas: [1, 0, 0, 0, -1, 0, -1, -1],
            loop_filter_mode_deltas: [0, 0],
            feature_enabled: [[false; AV1_SEG_LVL_MAX]; AV1_MAX_SEGMENTS],
            feature_value: [[0; AV1_SEG_LVL_MAX]; AV1_MAX_SEGMENTS],
            gm_params,
            film_grain: Av1FilmGrainParams::default(),
        }
    }
}

pub enum Av1FrameAction {
    ShowExisting {
        ref_slot: u8,
        refresh_frame_flags: u8,
        width: u32,
        height: u32,
    },
    DecodeFrame {
        seq: Av1SequenceHeader,
        header: Av1FrameHeader,
        tiles: Vec<Av1TileEntry>,
        bitstream: Vec<u8>,
    },
}

struct PendingAv1Frame {
    header: Av1FrameHeader,
    tiles: Vec<Av1TileEntry>,
    bitstream: Vec<u8>,
    tiles_received: usize,
}

pub struct Av1Parser {
    seq: Option<Av1SequenceHeader>,
    temporal_id: u8,
    spatial_id: u8,
    operating_point_idc: u16,
    refs: [Av1RefState; NUM_REF_FRAMES],
    pending: Option<PendingAv1Frame>,
}

fn tile_log2(blk_size: u32, target: u32) -> u8 {
    let mut k = 0u8;
    while (blk_size << k) < target {
        k += 1;
    }
    k
}

fn av1_get_relative_dist(seq: &Av1SequenceHeader, a: u32, b: u32) -> i32 {
    if !seq.enable_order_hint {
        return 0;
    }
    let diff = a.wrapping_sub(b);
    let m = 1u32 << seq.order_hint_bits_minus_1;
    ((diff & (m - 1)) as i32) - ((diff & m) as i32)
}

fn inverse_recenter(r: i32, v: i32) -> i32 {
    if v > 2 * r {
        v
    } else if (v & 1) != 0 {
        r - ((v + 1) >> 1)
    } else {
        r + (v >> 1)
    }
}

fn decode_signed_subexp_with_ref(sub_exp: u32, low: i32, high: i32, r: i32) -> i32 {
    let mx = high - low;
    let r_shifted = r - low;
    let v = sub_exp as i32;
    let u = if (r_shifted << 1) <= mx {
        inverse_recenter(r_shifted, v)
    } else {
        mx - 1 - inverse_recenter(mx - 1 - r_shifted, v)
    };
    u + low
}

fn round_two_signed(x: i64, n: u16) -> i64 {
    if n == 0 {
        return x;
    }
    if x < 0 {
        let ax = (-x) as u64;
        -(((ax + (1u64 << (n - 1))) >> n) as i64)
    } else {
        let ax = x as u64;
        ((ax + (1u64 << (n - 1))) >> n) as i64
    }
}

fn resolve_divisor(d: u32) -> (i16, u16) {
    let n = 31 - d.leading_zeros() as u16;
    let e = d - (1u32 << n);
    let f = if n > AV1_DIV_LUT_BITS {
        let shift = n - AV1_DIV_LUT_BITS;
        ((e as u64 + (1u64 << (shift - 1))) >> shift) as usize
    } else {
        (e << (AV1_DIV_LUT_BITS - n)) as usize
    };
    (AV1_DIV_LUT[f], n + AV1_DIV_LUT_PREC_BITS)
}

fn get_shear_params_valid(param: &[i32; 6]) -> bool {
    if param[2] <= 0 {
        return false;
    }
    let alpha = (param[2] - (1 << AV1_WARPEDMODEL_PREC_BITS)).clamp(i16::MIN as i32, i16::MAX as i32) as i64;
    let beta = param[3].clamp(i16::MIN as i32, i16::MAX as i32) as i64;
    let (divf, divs) = resolve_divisor(param[2].unsigned_abs());
    let v = (param[4] as i64) * (1i64 << AV1_WARPEDMODEL_PREC_BITS);
    let w = (param[3] as i64) * (param[4] as i64);
    let gamma = (round_two_signed(v * divf as i64, divs)).clamp(i16::MIN as i64, i16::MAX as i64);
    let delta = (param[5] as i64
        - round_two_signed(w * divf as i64, divs)
        - (1i64 << AV1_WARPEDMODEL_PREC_BITS))
        .clamp(i16::MIN as i64, i16::MAX as i64);

    let alpha = round_two_signed(alpha, AV1_WARP_PARAM_REDUCE_BITS) << AV1_WARP_PARAM_REDUCE_BITS;
    let beta = round_two_signed(beta, AV1_WARP_PARAM_REDUCE_BITS) << AV1_WARP_PARAM_REDUCE_BITS;
    let gamma = round_two_signed(gamma, AV1_WARP_PARAM_REDUCE_BITS) << AV1_WARP_PARAM_REDUCE_BITS;
    let delta = round_two_signed(delta, AV1_WARP_PARAM_REDUCE_BITS) << AV1_WARP_PARAM_REDUCE_BITS;

    if (4 * alpha.abs() + 7 * beta.abs()) >= (1i64 << AV1_WARPEDMODEL_PREC_BITS)
        || (4 * gamma.abs() + 4 * delta.abs()) >= (1i64 << AV1_WARPEDMODEL_PREC_BITS)
    {
        return false;
    }
    true
}

fn read_leb128(data: &[u8], pos: &mut usize) -> Result<usize, BitstreamError> {
    let mut val = 0u64;
    for i in 0..8 {
        if *pos >= data.len() {
            return Err(BitstreamError::UnexpectedEof);
        }
        let byte = data[*pos];
        *pos += 1;
        val |= ((byte & 0x7f) as u64) << (i * 7);
        if (byte & 0x80) == 0 {
            if val > u32::MAX as u64 {
                return Err(BitstreamError::InvalidSyntax("leb128 > u32"));
            }
            return Ok(val as usize);
        }
    }
    Err(BitstreamError::InvalidSyntax("leb128 > 8 bytes"))
}

impl Av1Parser {
    pub fn new() -> Self {
        Self {
            seq: None,
            temporal_id: 0,
            spatial_id: 0,
            operating_point_idc: 0,
            refs: Default::default(),
            pending: None,
        }
    }

    pub fn reset(&mut self) {
        self.pending = None;
        self.refs = Default::default();
    }

    /// Parses optional `av1C` extradata (4-byte config + optional Sequence Header OBU)
    /// or raw OBUs so keyframe packets that omit the sequence header still decode.
    pub fn parse_extradata(&mut self, extra: &[u8]) -> Result<(), BitstreamError> {
        if extra.is_empty() {
            return Ok(());
        }
        let obus = if extra.len() > 4 && (extra[0] & 0x7f) == 1 && (extra[0] & 0x80) != 0 {
            &extra[4..]
        } else {
            extra
        };
        let _ = self.parse_packet(obus)?;
        Ok(())
    }

    pub fn parse_packet(&mut self, packet: &[u8]) -> Result<Vec<Av1FrameAction>, BitstreamError> {
        let mut actions = Vec::new();
        let mut pos = 0usize;
        while pos < packet.len() {
            let hdr_byte = packet[pos];
            pos += 1;
            if (hdr_byte & 0x80) != 0 {
                return Err(BitstreamError::InvalidSyntax("obu_forbidden_bit set"));
            }
            let obu_type = (hdr_byte >> 3) & 0x0f;
            let ext_flag = (hdr_byte & 0x04) != 0;
            let has_size = (hdr_byte & 0x02) != 0;

            if ext_flag {
                if pos >= packet.len() {
                    return Err(BitstreamError::UnexpectedEof);
                }
                let ext = packet[pos];
                pos += 1;
                self.temporal_id = (ext >> 5) & 0x7;
                self.spatial_id = (ext >> 3) & 0x3;
            } else {
                self.temporal_id = 0;
                self.spatial_id = 0;
            }

            let payload_len = if has_size {
                read_leb128(packet, &mut pos)?
            } else {
                packet.len().saturating_sub(pos)
            };
            let end = pos
                .checked_add(payload_len)
                .ok_or(BitstreamError::InvalidSyntax("OBU size overflow"))?;
            if end > packet.len() {
                return Err(BitstreamError::UnexpectedEof);
            }
            let payload = &packet[pos..end];
            pos = end;

            match obu_type {
                AV1_OBU_SEQUENCE_HEADER => {
                    let seq = Self::parse_sequence_header(payload)?;
                    self.operating_point_idc = seq.operating_point_idc[0];
                    self.seq = Some(seq);
                    self.pending = None;
                }
                AV1_OBU_TEMPORAL_DELIMITER | AV1_OBU_PADDING | AV1_OBU_METADATA => {
                    if obu_type == AV1_OBU_TEMPORAL_DELIMITER {
                        self.pending = None;
                    }
                }
                AV1_OBU_TILE_LIST => {
                    return Err(BitstreamError::UnsupportedFeature("AV1 large-scale tile list"));
                }
                AV1_OBU_REDUNDANT_FRAME_HEADER => {
                    if self.pending.is_some() {
                        continue;
                    }
                    if let Some(act) = self.handle_frame_header(payload, false)? {
                        actions.push(act);
                    }
                }
                AV1_OBU_FRAME_HEADER => {
                    if let Some(act) = self.handle_frame_header(payload, false)? {
                        actions.push(act);
                    }
                }
                AV1_OBU_FRAME => {
                    if let Some(act) = self.handle_frame_header(payload, true)? {
                        actions.push(act);
                    }
                }
                AV1_OBU_TILE_GROUP => {
                    if let Some(act) = self.handle_tile_group(payload)? {
                        actions.push(act);
                    }
                }
                _ => {}
            }
        }
        Ok(actions)
    }

    fn parse_sequence_header(payload: &[u8]) -> Result<Av1SequenceHeader, BitstreamError> {
        let mut br = BitReader::new(payload);
        let seq_profile = br.read_bits(3)? as u8;
        if seq_profile > 2 {
            return Err(BitstreamError::UnsupportedFeature("AV1 profile > 2"));
        }
        let still_picture = br.read_bool()?;
        let reduced_still_picture_header = br.read_bool()?;

        let mut timing_info_present_flag = false;
        let mut equal_picture_interval = false;
        let mut decoder_model_info_present_flag = false;
        let mut buffer_delay_length_minus_1 = 0u8;
        let mut buffer_removal_time_length_minus_1 = 0u8;
        let mut frame_presentation_time_length_minus_1 = 0u8;
        let operating_points_cnt_minus_1: u8;
        let mut operating_point_idc = [0u16; 32];
        let mut decoder_model_present_for_this_op = [false; 32];

        if reduced_still_picture_header {
            operating_points_cnt_minus_1 = 0;
            let _seq_level_idx_0 = br.read_bits(5)?;
        } else {
            timing_info_present_flag = br.read_bool()?;
            if timing_info_present_flag {
                let _num_units = br.read_bits(32)?;
                let _time_scale = br.read_bits(32)?;
                equal_picture_interval = br.read_bool()?;
                if equal_picture_interval {
                    let _ = br.read_uvlc()?;
                }
                decoder_model_info_present_flag = br.read_bool()?;
                if decoder_model_info_present_flag {
                    buffer_delay_length_minus_1 = br.read_bits(5)? as u8;
                    let _num_units_dec = br.read_bits(32)?;
                    buffer_removal_time_length_minus_1 = br.read_bits(5)? as u8;
                    frame_presentation_time_length_minus_1 = br.read_bits(5)? as u8;
                }
            }

            let initial_display_delay_present_flag = br.read_bool()?;
            operating_points_cnt_minus_1 = br.read_bits(5)? as u8;
            for i in 0..=operating_points_cnt_minus_1 as usize {
                operating_point_idc[i] = br.read_bits(12)? as u16;
                let seq_level_idx = br.read_bits(5)?;
                if seq_level_idx > 7 {
                    let _seq_tier = br.read_bool()?;
                }
                if decoder_model_info_present_flag {
                    decoder_model_present_for_this_op[i] = br.read_bool()?;
                    if decoder_model_present_for_this_op[i] {
                        let n = buffer_delay_length_minus_1 + 1;
                        br.skip_bits(n as usize)?;
                        br.skip_bits(n as usize)?;
                        br.skip_bits(1)?;
                    }
                }
                if initial_display_delay_present_flag && br.read_bool()? {
                    br.skip_bits(4)?;
                }
            }
        }

        let frame_width_bits_minus_1 = br.read_bits(4)? as u8;
        let frame_height_bits_minus_1 = br.read_bits(4)? as u8;
        let max_frame_width_minus_1 = br.read_bits(frame_width_bits_minus_1 + 1)? as u16;
        let max_frame_height_minus_1 = br.read_bits(frame_height_bits_minus_1 + 1)? as u16;

        let frame_id_numbers_present_flag = if reduced_still_picture_header {
            false
        } else {
            br.read_bool()?
        };
        let mut delta_frame_id_length_minus_2 = 0u8;
        let mut additional_frame_id_length_minus_1 = 0u8;
        if frame_id_numbers_present_flag {
            delta_frame_id_length_minus_2 = br.read_bits(4)? as u8;
            additional_frame_id_length_minus_1 = br.read_bits(3)? as u8;
        }

        let use_128x128_superblock = br.read_bool()?;
        let enable_filter_intra = br.read_bool()?;
        let enable_intra_edge_filter = br.read_bool()?;

        let mut enable_interintra_compound = false;
        let mut enable_masked_compound = false;
        let mut enable_warped_motion = false;
        let mut enable_dual_filter = false;
        let mut enable_order_hint = false;
        let mut enable_jnt_comp = false;
        let mut enable_ref_frame_mvs = false;
        let mut seq_force_screen_content_tools = AV1_SELECT_SCREEN_CONTENT_TOOLS;
        let mut seq_force_integer_mv = AV1_SELECT_INTEGER_MV;
        let mut order_hint_bits_minus_1 = 0u8;

        if !reduced_still_picture_header {
            enable_interintra_compound = br.read_bool()?;
            enable_masked_compound = br.read_bool()?;
            enable_warped_motion = br.read_bool()?;
            enable_dual_filter = br.read_bool()?;
            enable_order_hint = br.read_bool()?;
            if enable_order_hint {
                enable_jnt_comp = br.read_bool()?;
                enable_ref_frame_mvs = br.read_bool()?;
            }
            let seq_choose_screen = br.read_bool()?;
            if !seq_choose_screen {
                seq_force_screen_content_tools = br.read_bit()?;
            }
            if seq_force_screen_content_tools > 0 {
                let seq_choose_int = br.read_bool()?;
                if !seq_choose_int {
                    seq_force_integer_mv = br.read_bit()?;
                }
            }
            if enable_order_hint {
                order_hint_bits_minus_1 = br.read_bits(3)? as u8;
            }
        }

        let enable_superres = br.read_bool()?;
        let enable_cdef = br.read_bool()?;
        let enable_restoration = br.read_bool()?;

        // color_config()
        let high_bitdepth = br.read_bool()?;
        let twelve_bit;
        let bit_depth;
        if seq_profile == 2 && high_bitdepth {
            twelve_bit = br.read_bool()?;
            bit_depth = if twelve_bit { 12 } else { 10 };
        } else {
            twelve_bit = false;
            bit_depth = if high_bitdepth { 10 } else { 8 };
        }
        let mono_chrome = if seq_profile == 1 {
            false
        } else {
            br.read_bool()?
        };
        let num_planes = if mono_chrome { 1 } else { 3 };
        let color_description_present = br.read_bool()?;
        let (color_primaries, transfer_characteristics, matrix_coefficients) =
            if color_description_present {
                (
                    br.read_bits(8)? as u8,
                    br.read_bits(8)? as u8,
                    br.read_bits(8)? as u8,
                )
            } else {
                (2, 2, 2)
            };

        let color_range;
        let subsampling_x;
        let subsampling_y;
        let mut chroma_sample_position = 0u8;
        let separate_uv_delta_q;

        if mono_chrome {
            color_range = br.read_bool()?;
            subsampling_x = 1;
            subsampling_y = 1;
            separate_uv_delta_q = false;
        } else if color_primaries == 1 && transfer_characteristics == 13 && matrix_coefficients == 0 {
            color_range = true;
            subsampling_x = 0;
            subsampling_y = 0;
            separate_uv_delta_q = br.read_bool()?;
        } else {
            color_range = br.read_bool()?;
            if seq_profile == 0 {
                subsampling_x = 1;
                subsampling_y = 1;
            } else if seq_profile == 1 {
                subsampling_x = 0;
                subsampling_y = 0;
            } else if bit_depth == 12 {
                subsampling_x = br.read_bit()?;
                subsampling_y = if subsampling_x != 0 {
                    br.read_bit()?
                } else {
                    0
                };
            } else {
                subsampling_x = 1;
                subsampling_y = 0;
            }
            if subsampling_x != 0 && subsampling_y != 0 {
                chroma_sample_position = br.read_bits(2)? as u8;
            }
            separate_uv_delta_q = br.read_bool()?;
        }

        let film_grain_params_present = br.read_bool()?;

        if bit_depth != 8 && bit_depth != 10 {
            return Err(BitstreamError::UnsupportedFeature("12-bit AV1"));
        }
        if mono_chrome || subsampling_x != 1 || subsampling_y != 1 {
            return Err(BitstreamError::UnsupportedFeature("non-4:2:0 AV1"));
        }

        Ok(Av1SequenceHeader {
            seq_profile,
            still_picture,
            reduced_still_picture_header,
            timing_info_present_flag,
            equal_picture_interval,
            decoder_model_info_present_flag,
            buffer_delay_length_minus_1,
            buffer_removal_time_length_minus_1,
            frame_presentation_time_length_minus_1,
            operating_points_cnt_minus_1,
            operating_point_idc,
            decoder_model_present_for_this_op,
            frame_width_bits_minus_1,
            frame_height_bits_minus_1,
            max_frame_width_minus_1,
            max_frame_height_minus_1,
            frame_id_numbers_present_flag,
            delta_frame_id_length_minus_2,
            additional_frame_id_length_minus_1,
            use_128x128_superblock,
            enable_filter_intra,
            enable_intra_edge_filter,
            enable_interintra_compound,
            enable_masked_compound,
            enable_warped_motion,
            enable_dual_filter,
            enable_order_hint,
            enable_jnt_comp,
            enable_ref_frame_mvs,
            seq_force_screen_content_tools,
            seq_force_integer_mv,
            order_hint_bits_minus_1,
            enable_superres,
            enable_cdef,
            enable_restoration,
            color_config: Av1ColorConfig {
                high_bitdepth,
                twelve_bit,
                mono_chrome,
                color_description_present,
                color_primaries,
                transfer_characteristics,
                matrix_coefficients,
                color_range,
                subsampling_x,
                subsampling_y,
                chroma_sample_position,
                separate_uv_delta_q,
            },
            film_grain_params_present,
            bit_depth,
            num_planes,
        })
    }

    fn set_frame_refs(
        seq: &Av1SequenceHeader,
        refs: &[Av1RefState; NUM_REF_FRAMES],
        last_frame_idx: u8,
        golden_frame_idx: u8,
        cur_order_hint: u32,
    ) -> [u8; AV1_REFS_PER_FRAME] {
        const REF_FRAME_LIST: [usize; 5] = [1, 2, 3, 5, 4]; // LAST2, LAST3, GOLDEN, ALTREF2, BWDREF (0-based into AV1_REFS_PER_FRAME)
        let mut ref_frame_idx = [255i8; AV1_REFS_PER_FRAME];
        ref_frame_idx[0] = last_frame_idx as i8; // LAST
        ref_frame_idx[3] = golden_frame_idx as i8; // GOLDEN

        let mut used = [false; NUM_REF_FRAMES];
        used[last_frame_idx as usize] = true;
        used[golden_frame_idx as usize] = true;

        let cur_frame_hint = 1i32 << seq.order_hint_bits_minus_1;
        let mut shifted_order_hints = [0i32; NUM_REF_FRAMES];
        for i in 0..NUM_REF_FRAMES {
            shifted_order_hints[i] =
                cur_frame_hint + av1_get_relative_dist(seq, refs[i].order_hint, cur_order_hint);
        }

        let mut latest_order_hint = shifted_order_hints[last_frame_idx as usize];
        let mut earliest_order_hint = shifted_order_hints[golden_frame_idx as usize];

        let mut best: i8 = -1;
        for i in 0..NUM_REF_FRAMES {
            let hint = shifted_order_hints[i];
            if !used[i] && hint >= cur_frame_hint && (best < 0 || hint >= latest_order_hint) {
                best = i as i8;
                latest_order_hint = hint;
            }
        }
        if best >= 0 {
            ref_frame_idx[6] = best; // ALTREF
            used[best as usize] = true;
        }

        let mut best: i8 = -1;
        for i in 0..NUM_REF_FRAMES {
            let hint = shifted_order_hints[i];
            if !used[i] && hint >= cur_frame_hint && (best < 0 || hint < earliest_order_hint) {
                best = i as i8;
                earliest_order_hint = hint;
            }
        }
        if best >= 0 {
            ref_frame_idx[4] = best; // BWDREF
            used[best as usize] = true;
        }

        let mut best: i8 = -1;
        for i in 0..NUM_REF_FRAMES {
            let hint = shifted_order_hints[i];
            if !used[i] && hint >= cur_frame_hint && (best < 0 || hint < earliest_order_hint) {
                best = i as i8;
                earliest_order_hint = hint;
            }
        }
        if best >= 0 {
            ref_frame_idx[5] = best; // ALTREF2
            used[best as usize] = true;
        }

        for slot in REF_FRAME_LIST {
            if ref_frame_idx[slot] < 0 {
                let mut best: i8 = -1;
                for j in 0..NUM_REF_FRAMES {
                    let hint = shifted_order_hints[j];
                    if !used[j] && hint < cur_frame_hint && (best < 0 || hint >= latest_order_hint)
                    {
                        best = j as i8;
                        latest_order_hint = hint;
                    }
                }
                if best >= 0 {
                    ref_frame_idx[slot] = best;
                    used[best as usize] = true;
                }
            }
        }

        let mut earliest_ref = 0u8;
        earliest_order_hint = i32::MAX;
        for i in 0..NUM_REF_FRAMES {
            let hint = shifted_order_hints[i];
            if i == 0 || hint < earliest_order_hint {
                earliest_ref = i as u8;
                earliest_order_hint = hint;
            }
        }
        let mut out = [0u8; AV1_REFS_PER_FRAME];
        for i in 0..AV1_REFS_PER_FRAME {
            out[i] = if ref_frame_idx[i] < 0 {
                earliest_ref
            } else {
                ref_frame_idx[i] as u8
            };
        }
        out
    }

    fn handle_frame_header(
        &mut self,
        payload: &[u8],
        also_tile_group: bool,
    ) -> Result<Option<Av1FrameAction>, BitstreamError> {
        let seq = self
            .seq
            .as_ref()
            .ok_or(BitstreamError::InvalidSyntax("AV1 frame before sequence header"))?
            .clone();
        let mut br = BitReader::new(payload);

        let id_len =
            seq.additional_frame_id_length_minus_1 + seq.delta_frame_id_length_minus_2 + 3;
        let all_frames = ((1u16 << NUM_REF_FRAMES) - 1) as u8;

        let frame_type: u8;
        let show_frame: bool;
        let showable_frame: bool;
        let error_resilient_mode: bool;

        if seq.reduced_still_picture_header {
            frame_type = AV1_FRAME_KEY;
            show_frame = true;
            showable_frame = false;
            error_resilient_mode = false;
        } else {
            let show_existing_frame = br.read_bool()?;
            if show_existing_frame {
                let map_idx = br.read_bits(3)? as u8;
                let ref_state = self.refs[map_idx as usize].clone();
                if !ref_state.valid {
                    return Err(BitstreamError::MissingReference(map_idx));
                }
                if seq.decoder_model_info_present_flag && !seq.equal_picture_interval {
                    br.skip_bits(seq.frame_presentation_time_length_minus_1 as usize + 1)?;
                }
                if seq.frame_id_numbers_present_flag {
                    let _display_frame_id = br.read_bits(id_len)?;
                }
                let refresh_flags = if ref_state.frame_type == AV1_FRAME_KEY {
                    all_frames
                } else {
                    0
                };
                if refresh_flags != 0 {
                    for i in 0..NUM_REF_FRAMES {
                        if (refresh_flags & (1 << i)) != 0 {
                            let mut copied = ref_state.clone();
                            copied.frame_id = ref_state.frame_id;
                            self.refs[i] = copied;
                        }
                    }
                }
                self.pending = None;
                return Ok(Some(Av1FrameAction::ShowExisting {
                    ref_slot: map_idx,
                    refresh_frame_flags: refresh_flags,
                    width: ref_state.upscaled_width,
                    height: ref_state.frame_height,
                }));
            }

            frame_type = br.read_bits(2)? as u8;
            show_frame = br.read_bool()?;
            if show_frame && seq.decoder_model_info_present_flag && !seq.equal_picture_interval {
                br.skip_bits(seq.frame_presentation_time_length_minus_1 as usize + 1)?;
            }
            showable_frame = if show_frame {
                frame_type != AV1_FRAME_KEY
            } else {
                br.read_bool()?
            };
            error_resilient_mode =
                if frame_type == AV1_FRAME_SWITCH || (frame_type == AV1_FRAME_KEY && show_frame) {
                    true
                } else {
                    br.read_bool()?
                };
        }

        let frame_is_intra = frame_type == AV1_FRAME_KEY || frame_type == AV1_FRAME_INTRA_ONLY;
        if frame_type == AV1_FRAME_KEY && show_frame {
            for r in &mut self.refs {
                r.valid = false;
                r.order_hint = 0;
            }
        }

        let disable_cdf_update = br.read_bool()?;
        let allow_screen_content_tools =
            if seq.seq_force_screen_content_tools == AV1_SELECT_SCREEN_CONTENT_TOOLS {
                br.read_bit()?
            } else {
                seq.seq_force_screen_content_tools
            };
        let force_integer_mv = if allow_screen_content_tools != 0 {
            if seq.seq_force_integer_mv == AV1_SELECT_INTEGER_MV {
                br.read_bit()?
            } else {
                seq.seq_force_integer_mv
            }
        } else {
            0
        };

        let current_frame_id = if seq.frame_id_numbers_present_flag {
            let fid = br.read_bits(id_len)?;
            let diff_len = seq.delta_frame_id_length_minus_2 + 2;
            for r in &mut self.refs {
                if fid > (1u32 << diff_len) {
                    if r.frame_id > fid || r.frame_id < (fid - (1u32 << diff_len)) {
                        r.valid = false;
                    }
                } else if r.frame_id > fid && r.frame_id < ((1u32 << id_len) + fid - (1u32 << diff_len)) {
                    r.valid = false;
                }
            }
            fid
        } else {
            0
        };

        let frame_size_override_flag = if frame_type == AV1_FRAME_SWITCH {
            true
        } else if seq.reduced_still_picture_header {
            false
        } else {
            br.read_bool()?
        };

        let order_hint_bits = if seq.enable_order_hint {
            seq.order_hint_bits_minus_1 + 1
        } else {
            0
        };
        let order_hint = if order_hint_bits > 0 {
            br.read_bits(order_hint_bits)?
        } else {
            0
        };

        let primary_ref_frame = if frame_is_intra || error_resilient_mode {
            AV1_PRIMARY_REF_NONE
        } else {
            br.read_bits(3)? as u8
        };

        if seq.decoder_model_info_present_flag && br.read_bool()? {
            for i in 0..=seq.operating_points_cnt_minus_1 as usize {
                if seq.decoder_model_present_for_this_op[i] {
                    let op_pt_idc = seq.operating_point_idc[i];
                    let in_temp = ((op_pt_idc >> self.temporal_id) & 1) != 0;
                    let in_spat = ((op_pt_idc >> (self.spatial_id + 8)) & 1) != 0;
                    if op_pt_idc == 0 || (in_temp && in_spat) {
                        br.skip_bits(seq.buffer_removal_time_length_minus_1 as usize + 1)?;
                    }
                }
            }
        }

        let refresh_frame_flags =
            if frame_type == AV1_FRAME_SWITCH || (frame_type == AV1_FRAME_KEY && show_frame) {
                all_frames
            } else {
                br.read_bits(8)? as u8
            };

        if (!frame_is_intra || refresh_frame_flags != all_frames) && seq.enable_order_hint {
            for r in &mut self.refs {
                if error_resilient_mode {
                    let ref_oh = br.read_bits(order_hint_bits)?;
                    if ref_oh != r.order_hint {
                        r.valid = false;
                    }
                }
            }
        }

        let mut ref_frame_idx = [0u8; AV1_REFS_PER_FRAME];
        let mut upscaled_width: u32;
        let mut frame_width: u32;
        let frame_height: u32;
        let render_width: u32;
        let render_height: u32;
        let mut use_superres = false;
        let mut coded_denom = 0u8;
        let allow_intrabc: bool;
        let mut allow_high_precision_mv = false;
        let mut interpolation_filter = 0u8;
        let mut is_motion_mode_switchable = false;
        let mut use_ref_frame_mvs = false;

        let parse_superres = |br: &mut BitReader,
                              seq: &Av1SequenceHeader,
                              up_w: u32|
         -> Result<(bool, u8, u32), BitstreamError> {
            let sr = if seq.enable_superres {
                br.read_bool()?
            } else {
                false
            };
            let (denom_val, coded) = if sr {
                let cd = br.read_bits(3)? as u8;
                (cd + AV1_SUPERRES_DENOM_MIN, cd)
            } else {
                (AV1_SUPERRES_NUM, 0)
            };
            let fw = (up_w * AV1_SUPERRES_NUM as u32 + (denom_val as u32) / 2) / denom_val as u32;
            Ok((sr, coded, fw))
        };

        let parse_frame_size = |br: &mut BitReader,
                                seq: &Av1SequenceHeader|
         -> Result<(u32, u32, bool, u8, u32), BitstreamError> {
            let (raw_w, raw_h) = if frame_size_override_flag {
                (
                    br.read_bits(seq.frame_width_bits_minus_1 + 1)? + 1,
                    br.read_bits(seq.frame_height_bits_minus_1 + 1)? + 1,
                )
            } else {
                (
                    seq.max_frame_width_minus_1 as u32 + 1,
                    seq.max_frame_height_minus_1 as u32 + 1,
                )
            };
            let (sr, cd, fw) = parse_superres(br, seq, raw_w)?;
            Ok((raw_w, raw_h, sr, cd, fw))
        };

        let parse_render_size = |br: &mut BitReader,
                                 fw: u32,
                                 fh: u32|
         -> Result<(u32, u32), BitstreamError> {
            if br.read_bool()? {
                Ok((br.read_bits(16)? + 1, br.read_bits(16)? + 1))
            } else {
                Ok((fw, fh))
            }
        };

        if frame_is_intra {
            let (up_w, fh, sr, cd, fw) = parse_frame_size(&mut br, &seq)?;
            upscaled_width = up_w;
            frame_width = fw;
            frame_height = fh;
            use_superres = sr;
            coded_denom = cd;
            let (rw, rh) = parse_render_size(&mut br, fw, fh)?;
            render_width = rw;
            render_height = rh;
            allow_intrabc = if allow_screen_content_tools != 0 && upscaled_width == frame_width {
                br.read_bool()?
            } else {
                false
            };
        } else {
            let short_sig = if seq.enable_order_hint {
                br.read_bool()?
            } else {
                false
            };
            if short_sig {
                let last_idx = br.read_bits(3)? as u8;
                let golden_idx = br.read_bits(3)? as u8;
                ref_frame_idx =
                    Self::set_frame_refs(&seq, &self.refs, last_idx, golden_idx, order_hint);
            }
            for i in 0..AV1_REFS_PER_FRAME {
                if !short_sig {
                    ref_frame_idx[i] = br.read_bits(3)? as u8;
                }
                if seq.frame_id_numbers_present_flag {
                    br.skip_bits(seq.delta_frame_id_length_minus_2 as usize + 2)?;
                }
            }
            for i in 0..AV1_REFS_PER_FRAME {
                if !self.refs[ref_frame_idx[i] as usize].valid {
                    return Err(BitstreamError::MissingReference(ref_frame_idx[i]));
                }
            }

            if frame_size_override_flag && !error_resilient_mode {
                let mut found = None;
                for i in 0..AV1_REFS_PER_FRAME {
                    if br.read_bool()? {
                        found = Some(ref_frame_idx[i]);
                        break;
                    }
                }
                if let Some(ridx) = found {
                    let rf = &self.refs[ridx as usize];
                    if !rf.valid {
                        return Err(BitstreamError::MissingReference(ridx));
                    }
                    upscaled_width = rf.upscaled_width;
                    frame_height = rf.frame_height;
                    render_width = rf.render_width;
                    render_height = rf.render_height;
                    let (sr, cd, fw) = parse_superres(&mut br, &seq, upscaled_width)?;
                    use_superres = sr;
                    coded_denom = cd;
                    frame_width = fw;
                } else {
                    let (up_w, fh, sr, cd, fw) = parse_frame_size(&mut br, &seq)?;
                    upscaled_width = up_w;
                    frame_width = fw;
                    frame_height = fh;
                    use_superres = sr;
                    coded_denom = cd;
                    let (rw, rh) = parse_render_size(&mut br, fw, fh)?;
                    render_width = rw;
                    render_height = rh;
                }
            } else {
                let (up_w, fh, sr, cd, fw) = parse_frame_size(&mut br, &seq)?;
                upscaled_width = up_w;
                frame_width = fw;
                frame_height = fh;
                use_superres = sr;
                coded_denom = cd;
                let (rw, rh) = parse_render_size(&mut br, fw, fh)?;
                render_width = rw;
                render_height = rh;
            }

            allow_high_precision_mv = if force_integer_mv != 0 {
                false
            } else {
                br.read_bool()?
            };
            interpolation_filter = if br.read_bool()? {
                AV1_INTERPOLATION_FILTER_SWITCHABLE
            } else {
                br.read_bits(2)? as u8
            };
            is_motion_mode_switchable = br.read_bool()?;
            use_ref_frame_mvs = if error_resilient_mode || !seq.enable_ref_frame_mvs {
                false
            } else {
                br.read_bool()?
            };
            allow_intrabc = false;
        }

        let disable_frame_end_update_cdf =
            if seq.reduced_still_picture_header || disable_cdf_update {
                true
            } else {
                br.read_bool()?
            };

        // tile_info()
        let mi_cols = 2 * ((frame_width + 7) >> 3);
        let mi_rows = 2 * ((frame_height + 7) >> 3);
        let sb_cols = if seq.use_128x128_superblock {
            (mi_cols + 31) >> 5
        } else {
            (mi_cols + 15) >> 4
        };
        let sb_rows = if seq.use_128x128_superblock {
            (mi_rows + 31) >> 5
        } else {
            (mi_rows + 15) >> 4
        };
        let sb_shift = if seq.use_128x128_superblock { 5u32 } else { 4u32 };
        let sb_size = sb_shift + 2;
        let max_tile_width_sb = AV1_MAX_TILE_WIDTH >> sb_size;
        let mut max_tile_area_sb = AV1_MAX_TILE_AREA >> (2 * sb_size);
        let min_log2_tile_cols = tile_log2(max_tile_width_sb, sb_cols);
        let max_log2_tile_cols = tile_log2(1, sb_cols.min(AV1_MAX_TILE_COLS as u32));
        let max_log2_tile_rows = tile_log2(1, sb_rows.min(AV1_MAX_TILE_ROWS as u32));
        let min_log2_tiles =
            min_log2_tile_cols.max(tile_log2(max_tile_area_sb, sb_rows * sb_cols));

        let uniform_tile_spacing_flag = br.read_bool()?;
        let mut width_in_sbs_minus_1 = [0u16; AV1_MAX_TILE_COLS];
        let mut height_in_sbs_minus_1 = [0u16; AV1_MAX_TILE_ROWS];
        let tile_cols_log2: u8;
        let tile_rows_log2: u8;
        let tile_cols: u16;
        let tile_rows: u16;

        if uniform_tile_spacing_flag {
            tile_cols_log2 = br.read_increment(min_log2_tile_cols as u32, max_log2_tile_cols as u32)? as u8;
            let tile_width_sb = (sb_cols + (1 << tile_cols_log2) - 1) >> tile_cols_log2;
            tile_cols = ((sb_cols + tile_width_sb - 1) / tile_width_sb) as u16;
            let min_log2_tile_rows = min_log2_tiles.saturating_sub(tile_cols_log2);
            tile_rows_log2 = br.read_increment(min_log2_tile_rows as u32, max_log2_tile_rows as u32)? as u8;
            let tile_height_sb = (sb_rows + (1 << tile_rows_log2) - 1) >> tile_rows_log2;
            tile_rows = ((sb_rows + tile_height_sb - 1) / tile_height_sb) as u16;

            for i in 0..tile_cols.saturating_sub(1) as usize {
                width_in_sbs_minus_1[i] = (tile_width_sb - 1) as u16;
            }
            if tile_cols > 0 {
                width_in_sbs_minus_1[tile_cols as usize - 1] =
                    (sb_cols - (tile_cols as u32 - 1) * tile_width_sb - 1) as u16;
            }
            for i in 0..tile_rows.saturating_sub(1) as usize {
                height_in_sbs_minus_1[i] = (tile_height_sb - 1) as u16;
            }
            if tile_rows > 0 {
                height_in_sbs_minus_1[tile_rows as usize - 1] =
                    (sb_rows - (tile_rows as u32 - 1) * tile_height_sb - 1) as u16;
            }
        } else {
            let mut widest_tile_sb = 0u32;
            let mut start_sb = 0u32;
            let mut i = 0usize;
            while start_sb < sb_cols && i < AV1_MAX_TILE_COLS {
                let max_w = (sb_cols - start_sb).min(max_tile_width_sb);
                let w_minus_1 = br.read_ns(max_w)?;
                width_in_sbs_minus_1[i] = w_minus_1 as u16;
                let size_sb = w_minus_1 + 1;
                widest_tile_sb = widest_tile_sb.max(size_sb);
                start_sb += size_sb;
                i += 1;
            }
            tile_cols = i as u16;
            tile_cols_log2 = tile_log2(1, i as u32);
            if min_log2_tiles > 0 {
                max_tile_area_sb = (sb_rows * sb_cols) >> (min_log2_tiles + 1);
            } else {
                max_tile_area_sb = sb_rows * sb_cols;
            }
            let max_tile_height_sb = (max_tile_area_sb / widest_tile_sb.max(1)).max(1);
            start_sb = 0;
            let mut r = 0usize;
            while start_sb < sb_rows && r < AV1_MAX_TILE_ROWS {
                let max_h = (sb_rows - start_sb).min(max_tile_height_sb);
                let h_minus_1 = br.read_ns(max_h)?;
                height_in_sbs_minus_1[r] = h_minus_1 as u16;
                start_sb += h_minus_1 + 1;
                r += 1;
            }
            tile_rows = r as u16;
            tile_rows_log2 = tile_log2(1, r as u32);
        }

        let context_update_tile_id;
        let tile_size_bytes_minus1;
        if tile_cols_log2 > 0 || tile_rows_log2 > 0 {
            context_update_tile_id = br.read_bits(tile_cols_log2 + tile_rows_log2)? as u16;
            tile_size_bytes_minus1 = br.read_bits(2)? as u8;
        } else {
            context_update_tile_id = 0;
            tile_size_bytes_minus1 = 0;
        }

        // quantization_params()
        let base_q_idx = br.read_bits(8)? as u8;
        let read_delta_q = |br: &mut BitReader| -> Result<i8, BitstreamError> {
            if br.read_bool()? {
                Ok(br.read_su(7)? as i8)
            } else {
                Ok(0)
            }
        };
        let delta_q_y_dc = read_delta_q(&mut br)?;
        let mut delta_q_u_dc = 0i8;
        let mut delta_q_u_ac = 0i8;
        let mut delta_q_v_dc = 0i8;
        let mut delta_q_v_ac = 0i8;
        if seq.num_planes > 1 {
            let diff_uv_delta = if seq.color_config.separate_uv_delta_q {
                br.read_bool()?
            } else {
                false
            };
            delta_q_u_dc = read_delta_q(&mut br)?;
            delta_q_u_ac = read_delta_q(&mut br)?;
            if diff_uv_delta {
                delta_q_v_dc = read_delta_q(&mut br)?;
                delta_q_v_ac = read_delta_q(&mut br)?;
            } else {
                delta_q_v_dc = delta_q_u_dc;
                delta_q_v_ac = delta_q_u_ac;
            }
        }
        let using_qmatrix = br.read_bool()?;
        let (qm_y, qm_u, qm_v) = if using_qmatrix {
            let y = br.read_bits(4)? as u8;
            let u = br.read_bits(4)? as u8;
            let v = if seq.color_config.separate_uv_delta_q {
                br.read_bits(4)? as u8
            } else {
                u
            };
            (y, u, v)
        } else {
            (0, 0, 0)
        };

        // segmentation_params()
        const SEG_BITS: [u8; AV1_SEG_LVL_MAX] = [8, 6, 6, 6, 6, 3, 0, 0];
        const SEG_SIGN: [bool; AV1_SEG_LVL_MAX] = [true, true, true, true, true, false, false, false];
        let segmentation_enabled = br.read_bool()?;
        let mut segmentation_update_map = false;
        let mut segmentation_temporal_update = false;
        let mut segmentation_update_data = false;
        let mut feature_enabled = [[false; AV1_SEG_LVL_MAX]; AV1_MAX_SEGMENTS];
        let mut feature_value = [[0i16; AV1_SEG_LVL_MAX]; AV1_MAX_SEGMENTS];

        if segmentation_enabled {
            if primary_ref_frame == AV1_PRIMARY_REF_NONE {
                segmentation_update_map = true;
                segmentation_update_data = true;
            } else {
                segmentation_update_map = br.read_bool()?;
                if segmentation_update_map {
                    segmentation_temporal_update = br.read_bool()?;
                }
                segmentation_update_data = br.read_bool()?;
            }
            for i in 0..AV1_MAX_SEGMENTS {
                let (ref_en, ref_val) = if primary_ref_frame == AV1_PRIMARY_REF_NONE {
                    (&[false; AV1_SEG_LVL_MAX], &[0i16; AV1_SEG_LVL_MAX])
                } else {
                    let prev_slot = ref_frame_idx[primary_ref_frame as usize] as usize;
                    (
                        &self.refs[prev_slot].feature_enabled[i],
                        &self.refs[prev_slot].feature_value[i],
                    )
                };
                for j in 0..AV1_SEG_LVL_MAX {
                    if segmentation_update_data {
                        let en = br.read_bool()?;
                        feature_enabled[i][j] = en;
                        if en && SEG_BITS[j] > 0 {
                            feature_value[i][j] = if SEG_SIGN[j] {
                                br.read_su(1 + SEG_BITS[j])? as i16
                            } else {
                                br.read_bits(SEG_BITS[j])? as i16
                            };
                        }
                    } else {
                        feature_enabled[i][j] = ref_en[j];
                        feature_value[i][j] = ref_val[j];
                    }
                }
            }
        }

        // delta_q_params & delta_lf_params
        let delta_q_present = if base_q_idx > 0 { br.read_bool()? } else { false };
        let delta_q_res = if delta_q_present {
            br.read_bits(2)? as u8
        } else {
            0
        };
        let (delta_lf_present, delta_lf_res, delta_lf_multi) = if delta_q_present {
            let p = if !allow_intrabc { br.read_bool()? } else { false };
            if p {
                (true, br.read_bits(2)? as u8, br.read_bool()?)
            } else {
                (false, 0, false)
            }
        } else {
            (false, 0, false)
        };

        let mut coded_lossless = true;
        for i in 0..AV1_MAX_SEGMENTS {
            let qindex = if feature_enabled[i][AV1_SEG_LVL_ALT_Q] {
                (base_q_idx as i32 + feature_value[i][AV1_SEG_LVL_ALT_Q] as i32).clamp(0, 255)
            } else {
                base_q_idx as i32
            };
            if qindex != 0
                || delta_q_y_dc != 0
                || delta_q_u_ac != 0
                || delta_q_u_dc != 0
                || delta_q_v_ac != 0
                || delta_q_v_dc != 0
            {
                coded_lossless = false;
                break;
            }
        }
        let all_lossless = coded_lossless && frame_width == upscaled_width;

        // loop_filter_params
        let mut loop_filter_level = [0u8; 4];
        let mut loop_filter_sharpness = 0u8;
        let mut loop_filter_delta_enabled = false;
        let mut loop_filter_delta_update = false;
        let mut loop_filter_ref_deltas = [1i8, 0, 0, 0, -1, 0, -1, -1];
        let mut loop_filter_mode_deltas = [0i8; 2];

        if !(coded_lossless || allow_intrabc) {
            loop_filter_level[0] = br.read_bits(6)? as u8;
            loop_filter_level[1] = br.read_bits(6)? as u8;
            if seq.num_planes > 1 && (loop_filter_level[0] != 0 || loop_filter_level[1] != 0) {
                loop_filter_level[2] = br.read_bits(6)? as u8;
                loop_filter_level[3] = br.read_bits(6)? as u8;
            }
            loop_filter_sharpness = br.read_bits(3)? as u8;
            loop_filter_delta_enabled = br.read_bool()?;
            if loop_filter_delta_enabled {
                if primary_ref_frame != AV1_PRIMARY_REF_NONE {
                    let prev_slot = ref_frame_idx[primary_ref_frame as usize] as usize;
                    loop_filter_ref_deltas = self.refs[prev_slot].loop_filter_ref_deltas;
                    loop_filter_mode_deltas = self.refs[prev_slot].loop_filter_mode_deltas;
                }
                loop_filter_delta_update = br.read_bool()?;
                if loop_filter_delta_update {
                    for i in 0..AV1_TOTAL_REFS_PER_FRAME {
                        if br.read_bool()? {
                            loop_filter_ref_deltas[i] = br.read_su(7)? as i8;
                        }
                    }
                    for i in 0..2 {
                        if br.read_bool()? {
                            loop_filter_mode_deltas[i] = br.read_su(7)? as i8;
                        }
                    }
                }
            }
        }

        // cdef_params
        let mut cdef_damping_minus_3 = 0u8;
        let mut cdef_bits = 0u8;
        let mut cdef_y_pri_strength = [0u8; 8];
        let mut cdef_y_sec_strength = [0u8; 8];
        let mut cdef_uv_pri_strength = [0u8; 8];
        let mut cdef_uv_sec_strength = [0u8; 8];
        if !(coded_lossless || allow_intrabc || !seq.enable_cdef) {
            cdef_damping_minus_3 = br.read_bits(2)? as u8;
            cdef_bits = br.read_bits(2)? as u8;
            for i in 0..(1usize << cdef_bits) {
                cdef_y_pri_strength[i] = br.read_bits(4)? as u8;
                cdef_y_sec_strength[i] = br.read_bits(2)? as u8;
                if seq.num_planes > 1 {
                    cdef_uv_pri_strength[i] = br.read_bits(4)? as u8;
                    cdef_uv_sec_strength[i] = br.read_bits(2)? as u8;
                }
            }
        }

        // lr_params
        let mut lr_type = [AV1_RESTORE_NONE; 3];
        let mut lr_unit_shift = 0u8;
        let mut lr_uv_shift = 0u8;
        if !(all_lossless || allow_intrabc || !seq.enable_restoration) {
            let mut uses_lr = false;
            let mut uses_chroma_lr = false;
            for i in 0..seq.num_planes as usize {
                lr_type[i] = br.read_bits(2)? as u8;
                if lr_type[i] != AV1_RESTORE_NONE {
                    uses_lr = true;
                    if i > 0 {
                        uses_chroma_lr = true;
                    }
                }
            }
            if uses_lr {
                let min_shift = if seq.use_128x128_superblock { 1 } else { 0 };
                lr_unit_shift = br.read_increment(min_shift, 2)? as u8;
                if seq.color_config.subsampling_x != 0
                    && seq.color_config.subsampling_y != 0
                    && uses_chroma_lr
                {
                    lr_uv_shift = br.read_bit()?;
                }
            }
        }

        // read_tx_mode
        let tx_mode = if coded_lossless {
            AV1_ONLY_4X4
        } else {
            br.read_increment(AV1_TX_MODE_LARGEST, AV1_TX_MODE_SELECT)? as u8
        };

        // frame_reference_mode
        let reference_select = if frame_is_intra { false } else { br.read_bool()? };

        // skip_mode_params
        let skip_mode_present = if frame_is_intra || !reference_select || !seq.enable_order_hint {
            false
        } else {
            let mut forward_idx: i32 = -1;
            let mut backward_idx: i32 = -1;
            let mut forward_hint = 0i32;
            let mut backward_hint = 0i32;
            for i in 0..AV1_REFS_PER_FRAME {
                let ref_hint = self.refs[ref_frame_idx[i] as usize].order_hint;
                let dist = av1_get_relative_dist(&seq, ref_hint, order_hint);
                if dist < 0 {
                    if forward_idx < 0
                        || av1_get_relative_dist(&seq, ref_hint, forward_hint as u32) > 0
                    {
                        forward_idx = i as i32;
                        forward_hint = ref_hint as i32;
                    }
                } else if dist > 0 {
                    if backward_idx < 0
                        || av1_get_relative_dist(&seq, ref_hint, backward_hint as u32) < 0
                    {
                        backward_idx = i as i32;
                        backward_hint = ref_hint as i32;
                    }
                }
            }
            let skip_allowed = if forward_idx < 0 {
                false
            } else if backward_idx >= 0 {
                true
            } else {
                let mut second_forward_idx: i32 = -1;
                let mut second_forward_hint = 0i32;
                for i in 0..AV1_REFS_PER_FRAME {
                    let ref_hint = self.refs[ref_frame_idx[i] as usize].order_hint;
                    if av1_get_relative_dist(&seq, ref_hint, forward_hint as u32) < 0 {
                        if second_forward_idx < 0
                            || av1_get_relative_dist(&seq, ref_hint, second_forward_hint as u32)
                                > 0
                        {
                            second_forward_idx = i as i32;
                            second_forward_hint = ref_hint as i32;
                        }
                    }
                }
                second_forward_idx >= 0
            };
            if skip_allowed { br.read_bool()? } else { false }
        };

        let allow_warped_motion =
            if frame_is_intra || error_resilient_mode || !seq.enable_warped_motion {
                false
            } else {
                br.read_bool()?
            };
        let reduced_tx_set = br.read_bool()?;

        // global_motion_params
        let mut gm_type = [AV1_WARP_MODEL_IDENTITY; AV1_TOTAL_REFS_PER_FRAME];
        let mut gm_params = [[0i32; 6]; AV1_TOTAL_REFS_PER_FRAME];
        let mut gm_invalid = [false; AV1_TOTAL_REFS_PER_FRAME];
        for r in 0..AV1_TOTAL_REFS_PER_FRAME {
            gm_params[r][2] = 1 << AV1_WARPEDMODEL_PREC_BITS;
            gm_params[r][5] = 1 << AV1_WARPEDMODEL_PREC_BITS;
        }
        if !frame_is_intra {
            for r in 1..AV1_TOTAL_REFS_PER_FRAME {
                let wtype = if br.read_bool()? {
                    if br.read_bool()? {
                        AV1_WARP_MODEL_ROTZOOM
                    } else if br.read_bool()? {
                        AV1_WARP_MODEL_TRANSLATION
                    } else {
                        AV1_WARP_MODEL_AFFINE
                    }
                } else {
                    AV1_WARP_MODEL_IDENTITY
                };
                gm_type[r] = wtype;

                let mut read_gm_param = |idx: usize,
                                         gm_params: &mut [[i32; 6]; AV1_TOTAL_REFS_PER_FRAME]|
                 -> Result<(), BitstreamError> {
                    let (abs_bits, prec_bits) = if idx < 2 {
                        if wtype == AV1_WARP_MODEL_TRANSLATION {
                            let d = if !allow_high_precision_mv { 1 } else { 0 };
                            (
                                AV1_GM_ABS_TRANS_ONLY_BITS - d,
                                AV1_GM_TRANS_ONLY_PREC_BITS - d,
                            )
                        } else {
                            (AV1_GM_ABS_TRANS_BITS, AV1_GM_TRANS_PREC_BITS)
                        }
                    } else {
                        (AV1_GM_ABS_ALPHA_BITS, AV1_GM_ALPHA_PREC_BITS)
                    };
                    let prev_gm = if primary_ref_frame == AV1_PRIMARY_REF_NONE {
                        gm_params[r][idx]
                    } else {
                        let prev_slot = ref_frame_idx[primary_ref_frame as usize] as usize;
                        self.refs[prev_slot].gm_params[r][idx]
                    };
                    let mx = 1i32 << abs_bits;
                    let num_syms = 2 * (1u32 << abs_bits) + 1;
                    let sub_exp = br.read_subexp(num_syms)?;
                    let prec_diff = AV1_WARPEDMODEL_PREC_BITS - prec_bits as i32;
                    let round = if (idx % 3) == 2 {
                        1 << AV1_WARPEDMODEL_PREC_BITS
                    } else {
                        0
                    };
                    let sub = if (idx % 3) == 2 {
                        1 << prec_bits
                    } else {
                        0
                    };
                    let r_val = (prev_gm >> prec_diff) - sub;
                    let decoded = decode_signed_subexp_with_ref(sub_exp, -mx, mx + 1, r_val);
                    gm_params[r][idx] = (decoded << prec_diff) + round;
                    Ok(())
                };

                if wtype >= AV1_WARP_MODEL_ROTZOOM {
                    read_gm_param(2, &mut gm_params)?;
                    read_gm_param(3, &mut gm_params)?;
                    if wtype == AV1_WARP_MODEL_AFFINE {
                        read_gm_param(4, &mut gm_params)?;
                        read_gm_param(5, &mut gm_params)?;
                    } else {
                        gm_params[r][4] = -gm_params[r][3];
                        gm_params[r][5] = gm_params[r][2];
                    }
                }
                if wtype >= AV1_WARP_MODEL_TRANSLATION {
                    read_gm_param(0, &mut gm_params)?;
                    read_gm_param(1, &mut gm_params)?;
                }
                gm_invalid[r] = !get_shear_params_valid(&gm_params[r]);
            }
        }

        // film_grain_params
        let mut film_grain = Av1FilmGrainParams::default();
        if seq.film_grain_params_present && (show_frame || showable_frame) {
            film_grain.apply_grain = br.read_bool()?;
            if film_grain.apply_grain {
                let seed = br.read_bits(16)? as u16;
                film_grain.grain_seed = seed;
                let update_grain = if frame_type == AV1_FRAME_INTER {
                    br.read_bool()?
                } else {
                    true
                };
                film_grain.update_grain = update_grain;
                if !update_grain {
                    let ref_idx = br.read_bits(3)? as u8;
                    film_grain = self.refs[ref_idx as usize].film_grain.clone();
                    film_grain.apply_grain = true;
                    film_grain.update_grain = false;
                    film_grain.film_grain_params_ref_idx = ref_idx;
                    film_grain.grain_seed = seed;
                } else {
                    film_grain.num_y_points = br.read_bits(4)? as u8;
                    if film_grain.num_y_points > 14 {
                        return Err(BitstreamError::InvalidSyntax("AV1 num_y_points > 14"));
                    }
                    for i in 0..film_grain.num_y_points as usize {
                        film_grain.point_y_value[i] = br.read_bits(8)? as u8;
                        film_grain.point_y_scaling[i] = br.read_bits(8)? as u8;
                    }
                    film_grain.chroma_scaling_from_luma = if seq.color_config.mono_chrome {
                        false
                    } else {
                        br.read_bool()?
                    };
                    if seq.color_config.mono_chrome
                        || film_grain.chroma_scaling_from_luma
                        || (seq.color_config.subsampling_x == 1
                            && seq.color_config.subsampling_y == 1
                            && film_grain.num_y_points == 0)
                    {
                        film_grain.num_cb_points = 0;
                        film_grain.num_cr_points = 0;
                    } else {
                        film_grain.num_cb_points = br.read_bits(4)? as u8;
                        if film_grain.num_cb_points > 10 {
                            return Err(BitstreamError::InvalidSyntax("AV1 num_cb_points > 10"));
                        }
                        for i in 0..film_grain.num_cb_points as usize {
                            film_grain.point_cb_value[i] = br.read_bits(8)? as u8;
                            film_grain.point_cb_scaling[i] = br.read_bits(8)? as u8;
                        }
                        film_grain.num_cr_points = br.read_bits(4)? as u8;
                        if film_grain.num_cr_points > 10 {
                            return Err(BitstreamError::InvalidSyntax("AV1 num_cr_points > 10"));
                        }
                        for i in 0..film_grain.num_cr_points as usize {
                            film_grain.point_cr_value[i] = br.read_bits(8)? as u8;
                            film_grain.point_cr_scaling[i] = br.read_bits(8)? as u8;
                        }
                    }
                    film_grain.grain_scaling_minus_8 = br.read_bits(2)? as u8;
                    film_grain.ar_coeff_lag = br.read_bits(2)? as u8;
                    let num_pos_luma =
                        2 * film_grain.ar_coeff_lag as usize * (film_grain.ar_coeff_lag as usize + 1);
                    let num_pos_chroma = if film_grain.num_y_points != 0 {
                        for i in 0..num_pos_luma {
                            film_grain.ar_coeffs_y_plus_128[i] = br.read_bits(8)? as u8;
                        }
                        num_pos_luma + 1
                    } else {
                        num_pos_luma
                    };
                    if film_grain.chroma_scaling_from_luma || film_grain.num_cb_points != 0 {
                        for i in 0..num_pos_chroma {
                            film_grain.ar_coeffs_cb_plus_128[i] = br.read_bits(8)? as u8;
                        }
                    }
                    if film_grain.chroma_scaling_from_luma || film_grain.num_cr_points != 0 {
                        for i in 0..num_pos_chroma {
                            film_grain.ar_coeffs_cr_plus_128[i] = br.read_bits(8)? as u8;
                        }
                    }
                    film_grain.ar_coeff_shift_minus_6 = br.read_bits(2)? as u8;
                    film_grain.grain_scale_shift = br.read_bits(2)? as u8;
                    if film_grain.num_cb_points != 0 {
                        film_grain.cb_mult = br.read_bits(8)? as u8;
                        film_grain.cb_luma_mult = br.read_bits(8)? as u8;
                        film_grain.cb_offset = br.read_bits(9)? as u16;
                    }
                    if film_grain.num_cr_points != 0 {
                        film_grain.cr_mult = br.read_bits(8)? as u8;
                        film_grain.cr_luma_mult = br.read_bits(8)? as u8;
                        film_grain.cr_offset = br.read_bits(9)? as u16;
                    }
                    film_grain.overlap_flag = br.read_bool()?;
                    film_grain.clip_to_restricted_range = br.read_bool()?;
                }
            }
        }

        let mut ref_widths = [0u32; NUM_REF_FRAMES];
        let mut ref_heights = [0u32; NUM_REF_FRAMES];
        let mut ref_valid = [false; NUM_REF_FRAMES];
        for i in 0..NUM_REF_FRAMES {
            ref_widths[i] = self.refs[i].frame_width;
            ref_heights[i] = self.refs[i].frame_height;
            ref_valid[i] = self.refs[i].valid;
        }

        let effective_force_int_mv = if frame_is_intra { 1 } else { force_integer_mv };
        let header = Av1FrameHeader {
            frame_type,
            show_frame,
            showable_frame,
            error_resilient_mode,
            disable_cdf_update,
            allow_screen_content_tools,
            force_integer_mv: effective_force_int_mv,
            current_frame_id,
            frame_size_override_flag,
            order_hint,
            primary_ref_frame,
            refresh_frame_flags,
            ref_frame_idx,
            upscaled_width,
            frame_width,
            frame_height,
            render_width,
            render_height,
            use_superres,
            coded_denom,
            allow_intrabc,
            allow_high_precision_mv,
            interpolation_filter,
            is_motion_mode_switchable,
            use_ref_frame_mvs,
            disable_frame_end_update_cdf,
            uniform_tile_spacing_flag,
            tile_cols,
            tile_rows,
            tile_cols_log2,
            tile_rows_log2,
            width_in_sbs_minus_1,
            height_in_sbs_minus_1,
            context_update_tile_id,
            tile_size_bytes_minus1,
            base_q_idx,
            delta_q_y_dc,
            delta_q_u_dc,
            delta_q_u_ac,
            delta_q_v_dc,
            delta_q_v_ac,
            using_qmatrix,
            qm_y,
            qm_u,
            qm_v,
            segmentation_enabled,
            segmentation_update_map,
            segmentation_temporal_update,
            segmentation_update_data,
            feature_enabled,
            feature_value,
            delta_q_present,
            delta_q_res,
            delta_lf_present,
            delta_lf_res,
            delta_lf_multi,
            loop_filter_level,
            loop_filter_sharpness,
            loop_filter_delta_enabled,
            loop_filter_delta_update,
            loop_filter_ref_deltas,
            loop_filter_mode_deltas,
            cdef_damping_minus_3,
            cdef_bits,
            cdef_y_pri_strength,
            cdef_y_sec_strength,
            cdef_uv_pri_strength,
            cdef_uv_sec_strength,
            lr_type,
            lr_unit_shift,
            lr_uv_shift,
            tx_mode,
            reference_select,
            skip_mode_present,
            allow_warped_motion,
            reduced_tx_set,
            gm_type,
            gm_params,
            gm_invalid,
            film_grain,
            ref_widths,
            ref_heights,
            ref_valid,
        };

        let total_tiles = (tile_cols as usize) * (tile_rows as usize);
        if total_tiles > AV1_MAX_TILES {
            return Err(BitstreamError::UnsupportedFeature("AV1 tile count > 256"));
        }

        self.pending = Some(PendingAv1Frame {
            header,
            tiles: Vec::with_capacity(total_tiles),
            bitstream: Vec::new(),
            tiles_received: 0,
        });

        if also_tile_group {
            br.byte_alignment()?;
            let off = br.byte_offset();
            if off > payload.len() {
                return Err(BitstreamError::UnexpectedEof);
            }
            return self.handle_tile_group(&payload[off..]);
        }

        Ok(None)
    }

    fn handle_tile_group(&mut self, payload: &[u8]) -> Result<Option<Av1FrameAction>, BitstreamError> {
        let seq = self
            .seq
            .as_ref()
            .ok_or(BitstreamError::InvalidSyntax("AV1 tile group without seq"))?
            .clone();
        let pending = self
            .pending
            .as_mut()
            .ok_or(BitstreamError::InvalidSyntax("AV1 tile group without frame header"))?;

        let num_tiles = (pending.header.tile_cols as usize) * (pending.header.tile_rows as usize);
        let mut br = BitReader::new(payload);
        let tile_start_and_end_present = if num_tiles > 1 { br.read_bool()? } else { false };
        let (tg_start, tg_end) = if num_tiles == 1 || !tile_start_and_end_present {
            (0usize, num_tiles - 1)
        } else {
            let tile_bits = pending.header.tile_cols_log2 + pending.header.tile_rows_log2;
            (
                br.read_bits(tile_bits)? as usize,
                br.read_bits(tile_bits)? as usize,
            )
        };
        if tg_end >= num_tiles || tg_start > tg_end {
            return Err(BitstreamError::InvalidSyntax("invalid AV1 tile range"));
        }
        br.byte_alignment()?;
        let data_start = br.byte_offset();
        if data_start > payload.len() {
            return Err(BitstreamError::UnexpectedEof);
        }
        let tile_bytes = &payload[data_start..];
        let base_off = pending.bitstream.len();
        pending.bitstream.extend_from_slice(tile_bytes);

        let mut cur = 0usize;
        let tile_cols = pending.header.tile_cols as usize;
        let size_bytes = (pending.header.tile_size_bytes_minus1 + 1) as usize;
        for tile_num in tg_start..=tg_end {
            let tile_row = (tile_num / tile_cols) as u16;
            let tile_col = (tile_num % tile_cols) as u16;
            if tile_num == tg_end {
                let sz = tile_bytes.len().saturating_sub(cur);
                pending.tiles.push(Av1TileEntry {
                    offset: (base_off + cur) as u32,
                    size: sz as u32,
                    row: tile_row,
                    column: tile_col,
                });
                break;
            }
            if tile_bytes.len().saturating_sub(cur) < size_bytes {
                return Err(BitstreamError::UnexpectedEof);
            }
            let mut sz = 0usize;
            for b in 0..size_bytes {
                sz |= (tile_bytes[cur + b] as usize) << (8 * b);
            }
            cur += size_bytes;
            sz += 1;
            if tile_bytes.len().saturating_sub(cur) < sz {
                return Err(BitstreamError::UnexpectedEof);
            }
            pending.tiles.push(Av1TileEntry {
                offset: (base_off + cur) as u32,
                size: sz as u32,
                row: tile_row,
                column: tile_col,
            });
            cur += sz;
        }
        pending.tiles_received += tg_end - tg_start + 1;

        if pending.tiles_received >= num_tiles {
            let completed = self.pending.take().unwrap();
            let hdr = &completed.header;
            for i in 0..NUM_REF_FRAMES {
                if (hdr.refresh_frame_flags & (1 << i)) != 0 {
                    self.refs[i] = Av1RefState {
                        valid: true,
                        frame_id: hdr.current_frame_id,
                        upscaled_width: hdr.upscaled_width,
                        frame_width: hdr.frame_width,
                        frame_height: hdr.frame_height,
                        render_width: hdr.render_width,
                        render_height: hdr.render_height,
                        frame_type: hdr.frame_type,
                        order_hint: hdr.order_hint,
                        loop_filter_ref_deltas: hdr.loop_filter_ref_deltas,
                        loop_filter_mode_deltas: hdr.loop_filter_mode_deltas,
                        feature_enabled: hdr.feature_enabled,
                        feature_value: hdr.feature_value,
                        gm_params: hdr.gm_params,
                        film_grain: hdr.film_grain.clone(),
                    };
                }
            }
            return Ok(Some(Av1FrameAction::DecodeFrame {
                seq,
                header: completed.header,
                tiles: completed.tiles,
                bitstream: completed.bitstream,
            }));
        }

        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bitreader_sbits_and_subexp() {
        // 0b1010_11_00 = 0xAC: bits: 1, 0, 1, 0, 1, 1, 0, 0
        // sbits_inv(3) -> mag=0b101=5, sign=0 -> +5
        let mut br = BitReader::new(&[0xAC]);
        assert_eq!(br.read_sbits_inv(3).unwrap(), 5);
        assert_eq!(br.read_bit().unwrap(), 1);
    }

    #[test]
    fn test_vp9_superframe_single_and_split() {
        let single = [0x82, 0x49, 0x83, 0x42];
        let s = split_vp9_superframe(&single).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0], &single);

        // 2 subframes of length 2 and 3, length_size = 1 (bits 3..4 = 0), count-1 = 1 -> marker = 0xC1
        let pkt = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xC1, 2, 3, 0xC1];
        let s = split_vp9_superframe(&pkt).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0], &[0xAA, 0xBB]);
        assert_eq!(s[1], &[0xCC, 0xDD, 0xEE]);
    }
}
