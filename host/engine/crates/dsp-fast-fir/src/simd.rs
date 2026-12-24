// SPDX-License-Identifier: MIT
//! One source, two machine codes.

/// Defines a function that is compiled twice: once for any machine and once with AVX2 and fused multiply-add,
/// chosen when it is called. Both do the same IEEE operations in the same order, so both give the same bits.
// SOURCE: common | run-time dispatch on processor features (Rust `target_feature`)
macro_rules! simd_fn {
    ($(#[$doc:meta])* $vis:vis fn $name:ident<$($T:ident: $B:path),+>($($arg:ident: $ty:ty),* $(,)?) $(-> $out:ty)? $body:block) => {
        $(#[$doc])*
        $vis fn $name<$($T: $B),+>($($arg: $ty),*) $(-> $out)? {
            #[inline(always)]
            fn body<$($T: $B),+>($($arg: $ty),*) $(-> $out)? $body
            #[cfg(target_arch = "x86_64")]
            {
                #[target_feature(enable = "avx2,fma")]
                fn wide<$($T: $B),+>($($arg: $ty),*) $(-> $out)? {
                    body::<$($T),+>($($arg),*)
                }
                if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") {
                    // SAFETY: the processor has both features.
                    return unsafe { wide::<$($T),+>($($arg),*) };
                }
            }
            body::<$($T),+>($($arg),*)
        }
    };
}
pub(crate) use simd_fn;
