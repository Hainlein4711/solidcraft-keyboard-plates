//! The layout text: rows separated by `|` or new lines, keys separated by commas. Each item is a
//! width in key units (`1.5`); a negative item (`-0.5`) is a gap of that width. A row may start
//! with an offset and a colon (`0.25: 1,1,1`), which shifts the whole row right.

pub const MAX_TEXT: usize = 4000;
pub const MAX_KEYS: usize = 150;
pub const MAX_ROWS: usize = 20;
pub const MAX_ROW_UNITS: f64 = 40.0;
pub const KEY_UNITS: (f64, f64) = (1.0, 10.0);
pub const MAX_GAP_UNITS: f64 = 20.0;
const MAX_ITEM_CHARS: usize = 24;

#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    /// Row, counted from the top row (0).
    pub row: usize,
    /// Left edge in key units from the start of the key area.
    pub x: f64,
    /// Width in key units.
    pub width: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub keys: Vec<Key>,
    pub rows: usize,
    /// The widest row, in key units, offsets and gaps included.
    pub width: f64,
}

impl Layout {
    /// Centre of `key` measured from the lower-left corner of the key area, for a key pitch
    /// of `pitch` mm across and down: x = pitch·(x + w/2), y counted up from the bottom row.
    pub fn centre(&self, key: &Key, pitch: [f64; 2]) -> [f64; 2] {
        let rows_below = self.rows.saturating_sub(key.row + 1) as f64;
        [
            pitch[0] * (key.x + key.width / 2.0),
            pitch[1] * (rows_below + 0.5),
        ]
    }
}

fn shown(item: &str) -> String {
    let short: String = item.chars().take(12).collect();
    if short.len() < item.len() {
        format!("\"{short}…\"")
    } else {
        format!("\"{short}\"")
    }
}

fn value(item: &str, row: usize, pos: usize) -> Result<f64, String> {
    let item = item.trim();
    if item.is_empty() {
        return Err(format!(
            "row {row}, item {pos} is empty (two commas in a row?)"
        ));
    }
    if item.chars().count() > MAX_ITEM_CHARS {
        return Err(format!("row {row}, item {pos} {} is too long", shown(item)));
    }
    match item.parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        _ => Err(format!(
            "row {row}, item {pos} {} is not a number of key units",
            shown(item)
        )),
    }
}

/// Reads the layout text. Errors are plain sentences for the `layout` field.
pub fn parse(text: &str) -> Result<Layout, String> {
    if text.len() > MAX_TEXT {
        return Err(format!("is longer than {MAX_TEXT} characters"));
    }
    let text = text.trim();
    if text.is_empty() {
        return Err("is empty: give at least one key, for example 1,1,1|1,1,1".into());
    }
    let mut keys = Vec::new();
    let mut width: f64 = 0.0;
    let mut rows = 0;
    for (index, raw) in text.split(['|', '\n']).enumerate() {
        let row = index + 1;
        if row > MAX_ROWS {
            return Err(format!("has more than {MAX_ROWS} rows"));
        }
        let line = raw.trim();
        if line.is_empty() {
            return Err(format!("row {row} is empty"));
        }
        let (offset, items) = match line.split_once(':') {
            Some((head, rest)) => {
                let off = value(head, row, 0)
                    .map_err(|_| format!("row {row}: the offset before ':' is not a number"))?;
                if !(0.0..=MAX_GAP_UNITS).contains(&off) {
                    return Err(format!(
                        "row {row}: the offset must be between 0 and {MAX_GAP_UNITS} units"
                    ));
                }
                (off, rest)
            }
            None => (0.0, line),
        };
        let mut x = offset;
        for (i, item) in items.split(',').enumerate() {
            let pos = i + 1;
            let v = value(item, row, pos)?;
            if v > 0.0 {
                if !(KEY_UNITS.0..=KEY_UNITS.1).contains(&v) {
                    return Err(format!(
                        "row {row}, item {pos}: a key must be {} to {} units wide",
                        KEY_UNITS.0, KEY_UNITS.1
                    ));
                }
                if keys.len() >= MAX_KEYS {
                    return Err(format!("has more than {MAX_KEYS} keys"));
                }
                keys.push(Key {
                    row: index,
                    x,
                    width: v,
                });
                x += v;
            } else if v < 0.0 {
                if -v > MAX_GAP_UNITS {
                    return Err(format!(
                        "row {row}, item {pos}: a gap can be at most {MAX_GAP_UNITS} units"
                    ));
                }
                x -= v;
            } else {
                return Err(format!(
                    "row {row}, item {pos} is 0: use a width for a key or a negative number for a gap"
                ));
            }
            if x > MAX_ROW_UNITS {
                return Err(format!("row {row} is wider than {MAX_ROW_UNITS} units"));
            }
        }
        width = width.max(x);
        rows = row;
    }
    if keys.is_empty() {
        return Err("has only gaps: give at least one key".into());
    }
    Ok(Layout { keys, rows, width })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIXTY: &str = "1,1,1,1,1,1,1,1,1,1,1,1,1,2\n\
                         1.5,1,1,1,1,1,1,1,1,1,1,1,1,1.5\n\
                         1.75,1,1,1,1,1,1,1,1,1,1,1,2.25\n\
                         2.25,1,1,1,1,1,1,1,1,1,1,2.75\n\
                         1.25,1.25,1.25,6.25,1.25,1.25,1.25,1.25";

    #[test]
    fn a_simple_grid() {
        let l = parse("1,1,1,1|1.5,1,1,1.5").unwrap();
        assert_eq!(l.rows, 2);
        assert_eq!(l.keys.len(), 8);
        assert_eq!(l.width, 5.0);
        assert_eq!(
            l.keys[4],
            Key {
                row: 1,
                x: 0.0,
                width: 1.5
            }
        );
        assert_eq!(
            l.keys[5],
            Key {
                row: 1,
                x: 1.5,
                width: 1.0
            }
        );
        assert_eq!(l.keys[7].x, 3.5);
    }

    #[test]
    fn new_lines_and_bars_both_split_rows_and_spaces_are_ignored() {
        let a = parse("1, 1 ,1\r\n 2,1 \n").unwrap();
        let b = parse("1,1,1|2,1").unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn gaps_and_offsets_move_keys() {
        let l = parse("1,-0.5,1|0.25: 1,1").unwrap();
        assert_eq!(l.keys[1].x, 1.5);
        assert_eq!(
            l.keys[2],
            Key {
                row: 1,
                x: 0.25,
                width: 1.0
            }
        );
        assert_eq!(l.width, 2.5);
    }

    #[test]
    fn a_sixty_percent_layout() {
        let l = parse(SIXTY).unwrap();
        assert_eq!(l.rows, 5);
        assert_eq!(l.keys.len(), 61);
        assert!((l.width - 15.0).abs() < 1e-9);
    }

    #[test]
    fn centres_are_pitch_times_x_plus_half_width() {
        let l = parse("1,2,1.5|0.5:1").unwrap();
        let p = [19.05, 19.05];
        for k in &l.keys {
            let c = l.centre(k, p);
            assert!((c[0] - 19.05 * (k.x + k.width / 2.0)).abs() < 1e-9);
        }
        assert_eq!(l.centre(&l.keys[0], p), [9.525, 19.05 * 1.5]);
        assert_eq!(l.centre(&l.keys[3], p), [19.05, 9.525]);
        // Choc-style pitch: 18 mm across, 17 mm down.
        let c = l.centre(&l.keys[2], [18.0, 17.0]);
        assert_eq!(c, [18.0 * 3.75, 17.0 * 1.5]);
    }

    #[test]
    fn hostile_text_is_refused_with_a_reason() {
        let cases = [
            ("", "is empty"),
            ("   \n ", "is empty"),
            ("1,,1", "item 2 is empty"),
            ("1|", "row 2 is empty"),
            ("1||1", "row 2 is empty"),
            ("1,NaN", "not a number"),
            ("1,inf", "not a number"),
            ("1,-inf", "not a number"),
            ("abc", "not a number"),
            ("1,0", "is 0"),
            ("0.5", "1 to 10 units"),
            ("11", "1 to 10 units"),
            ("1,-21", "at most 20"),
            ("x:1", "offset"),
            ("-1:1", "offset"),
            ("1:2:3", "not a number"),
            ("-1,-1", "only gaps"),
            ("10,10,10,10,1", "wider than 40"),
            ("1e400", "not a number"),
            ("1,99999999999999999999999999999", "too long"),
        ];
        for (text, want) in cases {
            let err = parse(text).unwrap_err();
            assert!(err.contains(want), "{text:?}: {err}");
        }
    }

    #[test]
    fn too_many_keys_rows_or_characters() {
        let row = vec!["1"; 15].join(",");
        let ten_rows = [row.as_str(); 10].join("|");
        assert_eq!(parse(&ten_rows).unwrap().keys.len(), 150);
        let eleven = [row.as_str(); 11].join("|");
        assert!(parse(&eleven).unwrap_err().contains("more than 150 keys"));
        let rows = vec!["1"; 21].join("|");
        assert!(parse(&rows).unwrap_err().contains("more than 20 rows"));
        let huge = "1,".repeat(5000);
        assert!(parse(&huge).unwrap_err().contains("longer than"));
        let odd = "\u{0}\u{7f}é,1";
        assert!(parse(odd).is_err());
    }
}
