//! The MD5 of a whole file, which keys `Songlengths.md5` (RFC 1321; `docs/Songlengths_format.txt`).

use sidra_sidfile::md5;

fn hex(digest: [u8; 16]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn md5_matches_the_rfc_1321_test_suite() {
    let suite: [(&[u8], &str); 7] = [
        (b"", "d41d8cd98f00b204e9800998ecf8427e"),
        (b"a", "0cc175b9c0f1b6a831c399e269772661"),
        (b"abc", "900150983cd24fb0d6963f7d28e17f72"),
        (b"message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
        (
            b"abcdefghijklmnopqrstuvwxyz",
            "c3fcd3d76192e4007dfb496cca67e13b",
        ),
        (
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
            "d174ab98d277d9f5a5611c2c9f419d9f",
        ),
        (
            b"12345678901234567890123456789012345678901234567890123456789012345678901234567890",
            "57edf4a22be3c955ac49da2e2107b67a",
        ),
    ];
    for (input, digest) in suite {
        assert_eq!(
            hex(md5(input)),
            digest,
            "{:?}",
            String::from_utf8_lossy(input)
        );
    }
}

#[test]
fn md5_pads_across_the_block_boundaries() {
    // Digests from the macOS `md5` tool.
    let cases = [
        (55, "04364420e25c512fd958a70738aa8f72"),
        (56, "668a72d5ba17f08e62dabcafad6db14b"),
        (63, "7dc2ca208106a2f703567bdff99d8981"),
        (64, "c1bb4f81d892b2d57947682aeb252456"),
        (65, "1bc932052302d074bdec39795fe00cf6"),
        (128, "d69cb61a6ee87200676eb0d4b90edbcb"),
    ];
    for (len, digest) in cases {
        assert_eq!(hex(md5(&vec![b'x'; len])), digest, "{len} bytes");
    }
}
