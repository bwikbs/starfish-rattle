//! The inverse DCT (T.81, A.3.3) in integers. The algorithm is that of C. Loeffler, A. Ligtenberg and G. Moschytz,
//! "Practical Fast 1-D DCT Algorithms with 11 Multiplications" (ICASSP 1989), in the variant with 12 of them.
//! The order of the steps, the 13 bits of the constants and where it rounds follow libjpeg's jidctint.c, and what wraps
//! around follows libjpeg-turbo's simd/x86_64/jidctint-avx2.asm, so that the samples are the same. Both are rewritten.

/// `value * 2^13`, rounded.
const fn fixed(value: f64) -> i32 {
    (value * 8192.0 + 0.5) as i32
}

const F_0_298: i32 = fixed(0.298631336);
const F_0_390: i32 = fixed(0.390180644);
const F_0_541: i32 = fixed(0.541196100);
const F_0_765: i32 = fixed(0.765366865);
const F_0_899: i32 = fixed(0.899976223);
const F_1_175: i32 = fixed(1.175875602);
const F_1_501: i32 = fixed(1.501321110);
const F_1_847: i32 = fixed(1.847759065);
const F_1_961: i32 = fixed(1.961570560);
const F_2_053: i32 = fixed(2.053119869);
const F_2_562: i32 = fixed(2.562915447);
const F_3_072: i32 = fixed(3.072711026);

/// The bits by which the first pass is more exact than its result needs.
const EXTRA: u32 = 2;

fn wrap(value: i32) -> i32 {
    value as i16 as i32
}

/// Eight values times `sqrt(8) * 2^13`. No step overflows if all of `x` are in the range of an `i16`.
/// The first sums wrap around in 16 bits, like those of the vector code.
/// Follows jidctint.c and jidctint-avx2.asm.
#[inline(always)]
fn transform(x: [i32; 8]) -> [i32; 8] {
    let z = (x[2] + x[6]) * F_0_541;
    let (c, d) = (z - x[6] * F_1_847, z + x[2] * F_0_765);
    let (a, b) = (wrap(x[0] + x[4]) << 13, wrap(x[0] - x[4]) << 13);
    let even = [a + d, b + c, b - c, a - d];

    let (z3, z4) = (wrap(x[7] + x[3]), wrap(x[5] + x[1]));
    let z5 = (z3 + z4) * F_1_175;
    let z1 = (x[7] + x[1]) * -F_0_899;
    let z2 = (x[5] + x[3]) * -F_2_562;
    let z3 = z5 - z3 * F_1_961;
    let z4 = z5 - z4 * F_0_390;
    let odd = [
        x[1] * F_1_501 + z1 + z4,
        x[3] * F_3_072 + z2 + z3,
        x[5] * F_2_053 + z2 + z4,
        x[7] * F_0_298 + z1 + z3,
    ];
    [
        even[0] + odd[0],
        even[1] + odd[1],
        even[2] + odd[2],
        even[3] + odd[3],
        even[3] - odd[3],
        even[2] - odd[2],
        even[1] - odd[1],
        even[0] - odd[0],
    ]
}

/// Multiplies a block with its quantization table and writes its samples to the first 8 columns of 8 rows of `to`.
/// The values between are kept in 16 bits. Only broken files exceed them, and get the same samples as from the vector
/// code of libjpeg-turbo. Follows jidctint.c and jidctint-avx2.asm.
pub fn idct(block: &[i16; 64], quant: &[u16; 64], to: &mut [u8], stride: usize) {
    let value = |i: usize| block[i].wrapping_mul(quant[i] as i16) as i32;
    if block[8..].iter().all(|&c| c == 0) {
        // Nothing changes from row to row, as in a lot of blocks.
        let samples = second_pass(std::array::from_fn(|i| wrap(value(i) << EXTRA)));
        for row in to.chunks_mut(stride).take(8) {
            row[..8].copy_from_slice(&samples);
        }
        return;
    }

    let mut half = [[0; 8]; 8];
    for column in 0..8 {
        let shift = 13 - EXTRA;
        for (row, value) in transform(std::array::from_fn(|i| value(i * 8 + column))).into_iter().enumerate() {
            half[row][column] = ((value + (1 << (shift - 1))) >> shift).clamp(-32768, 32767);
        }
    }
    for (x, row) in half.into_iter().zip(to.chunks_mut(stride)) {
        row[..8].copy_from_slice(&second_pass(x));
    }
}

/// A row of samples. Each pass leaves a factor of `sqrt(8)`, and 128 is the middle of the samples.
#[inline(always)]
fn second_pass(x: [i32; 8]) -> [u8; 8] {
    let shift = 13 + EXTRA + 3;
    transform(x).map(|value| (((value + (1 << (shift - 1))) >> shift) + 128).clamp(0, 255) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_to_the_formula() {
        // A.3.3 with floating point. The cosines of 0 to 8 times pi / 16.
        let quarter = [1.0, 0.980785280, 0.923879533, 0.831469612, 0.707106781, 0.555570233, 0.382683432, 0.195090322, 0.0];
        let cosine = |n: usize| match n % 32 {
            n @ 0..=8 => quarter[n],
            n @ 9..=16 => -quarter[16 - n],
            n @ 17..=24 => -quarter[n - 16],
            n => quarter[32 - n],
        };
        let mut state = 1_u32;
        for round in 0..200 {
            let mut block = [0_i16; 64];
            for value in &mut block[..=round % 64] {
                state = state.wrapping_mul(1103515245).wrapping_add(12345);
                *value = (state >> 24) as i16 - 128;
            }
            let mut got = [0; 64];
            idct(&block, &[1; 64], &mut got, 8);
            for y in 0..8 {
                for x in 0..8 {
                    let mut sum = 0.0_f64;
                    for (i, &value) in block.iter().enumerate() {
                        let (v, u) = (i / 8, i % 8);
                        let scale = if u == 0 { quarter[4] } else { 1.0 } * if v == 0 { quarter[4] } else { 1.0 };
                        sum += scale * value as f64 * cosine((2 * x + 1) * u) * cosine((2 * y + 1) * v);
                    }
                    let want = (sum / 4.0 + 128.0).clamp(0.0, 255.0);
                    assert!((got[y * 8 + x] as f64 - want).abs() < 0.6, "round {round}: {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn the_largest_values_do_not_overflow() {
        // Every combination of signs in a row or a column, also in both passes.
        for signs in 0..256_usize {
            let x: [i32; 8] = std::array::from_fn(|i| if signs >> i & 1 == 0 { 32767 } else { -32768 });
            transform(x);
            let block: [i16; 64] = std::array::from_fn(|i| x[if signs % 2 == 0 { i / 8 } else { i % 8 }] as i16);
            for quant in [1, 255, 32768, 65535] {
                idct(&block, &[quant; 64], &mut [0; 64], 8);
                let first_row: [i16; 64] = std::array::from_fn(|i| if i < 8 { block[i] } else { 0 });
                idct(&first_row, &[quant; 64], &mut [0; 64], 8);
            }
        }
    }

    #[test]
    fn a_block_of_equal_rows_is_like_any_other() {
        for value in -2000..2000 {
            let mut block = [0; 64];
            block[0] = value;
            block[3] = value / 3;
            let mut flat = [0; 64];
            idct(&block, &[1; 64], &mut flat, 8);
            // Too small to change a sample, but the shortcut is not taken.
            let mut quant = [1; 64];
            quant[63] = 0;
            block[63] = 1;
            let mut other = [0; 64];
            idct(&block, &quant, &mut other, 8);
            assert_eq!(flat, other);
        }
    }
}
