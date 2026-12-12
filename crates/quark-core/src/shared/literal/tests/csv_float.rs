//! Differential checks against the float formatter used before the CSV buffer rewrite.

use super::super::{python_float_repr, write_python_float_repr};

#[test]
fn csv_float_formatter_preserves_previous_bytes() {
    let mut bits = 0x123456789abcdef0_u64;
    let mut out = String::with_capacity(64);
    for x in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
        -0.0,
        1e-4,
        1e16,
    ]
    .into_iter()
    .chain((0..100_000).map(|_| {
        bits ^= bits << 13;
        bits ^= bits >> 7;
        bits ^= bits << 17;
        f64::from_bits(bits)
    })) {
        out.clear();
        out.push_str("existing buffer:");
        write_python_float_repr(&mut out, x);
        let expected = previous_repr(x);
        assert_eq!(&out[16..], expected, "bits {:x}", x.to_bits());
        assert_eq!(python_float_repr(x), expected);
    }
}

fn previous_repr(x: f64) -> String {
    let scientific = format!("{x:e}");
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return scientific;
    };
    let Ok(exponent) = exponent.parse::<i32>() else {
        return scientific;
    };
    let (sign, mantissa) = match mantissa.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", mantissa),
    };
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();

    if !(-4..16).contains(&exponent) {
        let (head, tail) = digits.split_at(1);
        let point = if tail.is_empty() { "" } else { "." };
        let exponent_sign = if exponent < 0 { '-' } else { '+' };
        return format!(
            "{sign}{head}{point}{tail}e{exponent_sign}{:02}",
            exponent.abs()
        );
    }
    match usize::try_from(exponent) {
        Ok(point) if digits.len() > point + 1 => {
            let (whole, fraction) = digits.split_at(point + 1);
            format!("{sign}{whole}.{fraction}")
        }
        Ok(point) => format!("{sign}{digits}{}.0", "0".repeat(point + 1 - digits.len())),
        Err(_) => format!(
            "{sign}0.{}{digits}",
            "0".repeat(exponent.unsigned_abs() as usize - 1)
        ),
    }
}
