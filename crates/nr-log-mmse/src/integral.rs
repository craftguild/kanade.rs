/// Positive-argument exponential integral using its convergent series or
/// continued fraction. This is a mathematical utility, not a noise estimate.
pub fn e1(x: f32) -> f32 {
    if x <= 1.0 {
        let (mut term, mut series) = (1.0, 0.0);
        for n in 1..=16 {
            term *= -x / n as f32;
            series += term / n as f32;
        }
        -0.577_215_7 - x.ln() - series
    } else {
        let mut b = x + 1.0;
        let mut c = 1e30;
        let mut d = 1.0 / b;
        let mut result = d;
        for n in 1..=32 {
            let a = -(n * n) as f32;
            b += 2.0;
            d = 1.0 / (a * d + b).max(1e-30);
            c = b + a / c;
            let change = c * d;
            result *= change;
            if (change - 1.0).abs() < 1e-6 {
                break;
            }
        }
        result * (-x).exp()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn exponential_integral_matches_known_values() {
        for (x, expected) in [
            (0.1, 1.822_924),
            (1.0, 0.219_383_94),
            (2.0, 0.048_900_51),
            (10.0, 4.156_969e-6),
        ] {
            assert!((super::e1(x) - expected).abs() < expected * 1e-5);
        }
    }
}
