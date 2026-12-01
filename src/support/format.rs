//! ビュー用のフィルター。

/// 3 桁区切り（12480 → `12,480`）。
pub fn thousands(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if value < 0 { format!("-{out}") } else { out }
}

/// 相対時刻（「3 分前」など）。読めない値は空文字。
pub fn ago(value: String) -> String {
    let Ok(then) = value.parse::<laravel::time::Timestamp>() else {
        return String::new();
    };
    let seconds = (laravel::time::Timestamp::now().as_second() - then.as_second()).max(0);
    match seconds {
        0..60 => "たった今".to_owned(),
        60..3600 => format!("{} 分前", seconds / 60),
        3600..86_400 => format!("{} 時間前", seconds / 3600),
        86_400..2_592_000 => format!("{} 日前", seconds / 86_400),
        2_592_000..31_536_000 => format!("{} か月前", seconds / 2_592_000),
        _ => format!("{} 年前", seconds / 31_536_000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[laravel::test]
    fn formats_thousands() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(12_480), "12,480");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(thousands(-1_000), "-1,000");
    }
}
