use super::{ByteSize, Unit};
use proptest::prelude::*;

const KB: u64 = 1024;
const MB: u64 = KB * 1024;
const GB: u64 = MB * 1024;

fn text(bytes: u64) -> String {
    ByteSize::new(bytes).to_string()
}

#[test]
fn shows_bytes_without_decimals() {
    assert_eq!(text(0), "0 B");
    assert_eq!(text(1), "1 B");
    assert_eq!(text(1023), "1023 B");
}

#[test]
fn changes_unit_every_1024() {
    assert_eq!(text(KB), "1.0 KB");
    assert_eq!(text(MB), "1.0 MB");
    assert_eq!(text(GB), "1.0 GB");
    assert_eq!(text(GB * 1024), "1.0 TB");
    assert_eq!(text(GB * MB), "1.0 PB");
    assert_eq!(text(GB * GB), "1.0 EB");
}

#[test]
fn rounds_half_up_to_one_decimal() {
    assert_eq!(text(1536), "1.5 KB");
    // 1,0498 KB e 1,0508 KB ficam dos dois lados da metade.
    assert_eq!(text(1075), "1.0 KB");
    assert_eq!(text(1076), "1.1 KB");
    // 1,25 KB é exatamente a metade entre 1,2 e 1,3.
    assert_eq!(text(1280), "1.3 KB");
}

#[test]
fn never_shows_1024_of_a_unit() {
    assert_eq!(text(MB - 1), "1.0 MB");
    assert_eq!(text(GB - 1), "1.0 GB");
}

#[test]
fn formats_the_largest_value() {
    assert_eq!(text(u64::MAX), "16.0 EB");
}

#[test]
fn sum_of_nothing_is_zero() {
    assert_eq!(ByteSize::checked_sum([]), Some(ByteSize::ZERO));
}

#[test]
fn sum_reports_overflow() {
    let max = ByteSize::new(u64::MAX);
    assert_eq!(max.checked_add(ByteSize::ZERO), Some(max));
    assert_eq!(max.checked_add(ByteSize::new(1)), None);
    assert_eq!(ByteSize::checked_sum([max, ByteSize::new(1)]), None);
}

/// Valores de todas as ordens de grandeza, não só os próximos do máximo.
fn any_magnitude() -> impl Strategy<Value = u64> {
    (any::<u64>(), 0..64_u32).prop_map(|(value, shift)| value >> shift)
}

proptest! {
    #[test]
    fn rounding_error_is_at_most_half_a_tenth(bytes in any_magnitude()) {
        let human = ByteSize::new(bytes).to_human();
        let unit = u128::from(human.unit().bytes());
        let tenths = u128::from(human.whole() * 10 + human.tenth());
        // |mostrado - real| <= unidade / 20, sem usar ponto flutuante.
        prop_assert!((tenths * unit).abs_diff(u128::from(bytes) * 10) * 2 <= unit);
    }

    #[test]
    fn shown_value_fits_its_unit(bytes in any_magnitude()) {
        let human = ByteSize::new(bytes).to_human();
        prop_assert!(human.whole() < 1024);
        prop_assert!(human.unit() == Unit::Bytes || human.whole() >= 1);
        prop_assert!(human.unit() != Unit::Bytes || human.tenth() == 0);
    }

    #[test]
    fn larger_size_never_looks_smaller(a in any_magnitude(), b in any_magnitude()) {
        let shown = |bytes| {
            let human = ByteSize::new(bytes).to_human();
            u128::from(human.whole() * 10 + human.tenth()) * u128::from(human.unit().bytes())
        };
        prop_assert!(shown(a.min(b)) <= shown(a.max(b)));
    }

    #[test]
    fn sum_matches_wider_arithmetic(values in prop::collection::vec(any_magnitude(), 0..50)) {
        let expected: u128 = values.iter().copied().map(u128::from).sum();
        let sum = ByteSize::checked_sum(values.into_iter().map(ByteSize::new));
        prop_assert_eq!(sum.map(ByteSize::bytes), u64::try_from(expected).ok());
    }
}
