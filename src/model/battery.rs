//! Battery charge estimated from the cell voltage the controller reports.

/// Approximate Li-ion state of charge from the cell voltage.
#[must_use]
pub fn percent(mv: u16) -> Option<u8> {
    const CURVE: [(u16, u8); 9] = [
        (3300, 0),
        (3500, 5),
        (3600, 10),
        (3700, 25),
        (3750, 40),
        (3800, 55),
        (3900, 72),
        (4000, 88),
        (4100, 100),
    ];
    if mv == 0 {
        return None;
    }
    let mut prev = CURVE[0];
    if mv <= prev.0 {
        return Some(0);
    }
    for point in CURVE {
        if mv <= point.0 {
            let span = u32::from(point.0 - prev.0);
            let pos = u32::from(mv - prev.0);
            let pct = u32::from(prev.1) + (u32::from(point.1 - prev.1) * pos) / span;
            return u8::try_from(pct).ok();
        }
        prev = point;
    }
    Some(100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_curve() {
        assert_eq!(percent(0), None);
        assert_eq!(percent(3200), Some(0));
        assert_eq!(percent(3800), Some(55));
        assert_eq!(percent(3850), Some(63));
        assert_eq!(percent(4200), Some(100));
    }
}
