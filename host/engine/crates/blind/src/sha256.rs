// SPDX-License-Identifier: MIT
//! SHA-256, so that anybody can check with a common tool that the hidden order was not changed under way.
// SOURCE: public | NIST FIPS 180-4 (2015), sections 4.1.2, 5.1.1, 5.3.3 and 6.2; the constants are the roots of the first primes, computed here

/// The first 32 bits of the fraction of the square root (`cube` false) or cube root of `n`, in whole numbers.
fn root(n: u128, cube: bool) -> u32 {
    // The largest x with x^2 <= n 2^64, or x^3 <= n 2^96.
    let (mut low, mut high) = (0u128, 1u128 << 36);
    while high - low > 1 {
        let x = (low + high) / 2;
        // 36 bits cubed fit into 108.
        if if cube { x * x * x <= n << 96 } else { x * x <= n << 64 } { low = x } else { high = x }
    }
    low as u32
}

fn primes() -> impl Iterator<Item = u128> {
    (2u128..).filter(|n| (2..*n).take_while(|d| d * d <= *n).all(|d| n % d != 0))
}

pub fn sha256_hex(data: &[u8]) -> String {
    let k: Vec<u32> = primes().take(64).map(|p| root(p, true)).collect();
    let mut h: Vec<u32> = primes().take(8).map(|p| root(p, false)).collect();
    let mut text = data.to_vec();
    text.push(0x80);
    while text.len() % 64 != 56 {
        text.push(0);
    }
    text.extend((data.len() as u64 * 8).to_be_bytes());
    for block in text.chunks_exact(64) {
        let mut w: Vec<u32> = block.chunks_exact(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])).collect();
        for t in 16..64 {
            let (a, b) = (w[t - 15], w[t - 2]);
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
            w.push(w[t - 16].wrapping_add(s0).wrapping_add(w[t - 7]).wrapping_add(s1));
        }
        let mut v = h.clone();
        for t in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let choose = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let one = v[7].wrapping_add(s1).wrapping_add(choose).wrapping_add(k[t]).wrapping_add(w[t]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let most = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            v.rotate_right(1);
            v[4] = v[4].wrapping_add(one);
            v[0] = one.wrapping_add(s0).wrapping_add(most);
        }
        h.iter_mut().zip(&v).for_each(|(a, b)| *a = a.wrapping_add(*b));
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::sha256_hex;

    /// SOURCE: public | NIST, examples for FIPS 180-4; the lengths around a block were compared with Python's hashlib
    #[test]
    fn it_is_sha_256() {
        for (text, sum) in [
            ("".to_string(), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
            ("abc".into(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
            ("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq".into(), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"),
            ("a".repeat(55), "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"),
            ("a".repeat(63), "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34"),
            ("a".repeat(64), "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"),
            ("a".repeat(119), "31eba51c313a5c08226adf18d4a359cfdfd8d2e816b13f4af952f7ea6584dcfb"),
            ("a".repeat(1_000), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"),
        ] {
            assert_eq!(sha256_hex(text.as_bytes()), sum, "{} characters", text.len());
        }
    }
}
