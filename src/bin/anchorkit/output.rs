//! Output formatting shared by several subcommands.

use crate::exit_code;

// ── ascii table renderer ─────────────────────────────────────────────────────

/// Renders a simple ASCII table from headers and rows.
///
/// Each inner `Vec<String>` is one row; the number of elements must match
/// `headers.len()`.  Column widths are computed automatically.
pub fn print_ascii_table(headers: &[&str], rows: &[Vec<String>]) {
    println!("{}", format_ascii_table(headers, rows));
}

/// Pure form of [`print_ascii_table`]: returns the table text instead of
/// printing it, so it can be tested and composed into larger buffers.
///
/// For empty rows, returns just the header/separator frame (matching the
/// original `print_ascii_table` behavior) so callers that expect an empty
/// table frame get it. Callers that want a custom empty message should check
/// `rows.is_empty()` before calling.
pub fn format_ascii_table(headers: &[&str], rows: &[Vec<String>]) -> String {
    // Compute column widths: max of header width and all cell widths.
    let mut widths: Vec<usize> = headers.iter().map(|h| h.len()).collect();
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            if i < widths.len() {
                widths[i] = widths[i].max(cell.len());
            }
        }
    }

    let separator = {
        let parts: Vec<String> = widths.iter().map(|w| "-".repeat(w + 2)).collect();
        format!("+{}+", parts.join("+"))
    };

    let mut out = String::new();

    // Header row
    out.push_str(&separator);
    out.push('\n');
    let header_row: Vec<String> = headers
        .iter()
        .zip(widths.iter())
        .map(|(h, w)| format!(" {:w$} ", h, w = w))
        .collect();
    out.push_str(&format!("|{}|", header_row.join("|")));
    out.push('\n');
    out.push_str(&separator);
    out.push('\n');

    // Data rows
    for row in rows {
        let cells: Vec<String> = row
            .iter()
            .zip(widths.iter())
            .map(|(c, w)| format!(" {:w$} ", c, w = w))
            .collect();
        out.push_str(&format!("|{}|", cells.join("|")));
        out.push('\n');
    }
    out.push_str(&separator);
    // No trailing newline — let the caller decide (println! adds one, or buffer composes cleanly)

    out
}

// ── output format validation ──────────────────────────────────────────────────

/// Returns `true` if the format string is one of the three accepted values.
/// Prints an error and exits on invalid input.
pub fn validate_output_format(output: &str) {
    if !matches!(output, "json" | "text" | "table") {
        eprintln!("❌ Invalid output format '{}'. Use 'json', 'text', or 'table'", output);
        std::process::exit(exit_code::USAGE);
    }
}

// ── timestamps ────────────────────────────────────────────────────────────────

pub fn format_timestamp(ts: u64) -> String {
    // ts is Unix timestamp in seconds
    let secs_per_day = 86400;
    let secs_per_hour = 3600;
    let secs_per_minute = 60;

    let days = ts / secs_per_day;
    let hours = (ts % secs_per_day) / secs_per_hour;
    let minutes = (ts % secs_per_hour) / secs_per_minute;
    let seconds = ts % secs_per_minute;

    format!("{}d {:02}h {:02}m {:02}s", days, hours, minutes, seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_ascii_table_empty_rows_returns_header_frame() {
        let headers = &["Col1", "Col2"];
        let rows: Vec<Vec<String>> = vec![];
        let out = format_ascii_table(headers, &rows);
        assert!(out.contains("+------+------+")); // separator
        assert!(out.contains("| Col1 | Col2 |")); // header row
        assert!(!out.ends_with('\n')); // no trailing newline
    }

    #[test]
    fn format_ascii_table_single_row() {
        let headers = &["Name", "Value"];
        let rows = vec![vec!["foo".to_string(), "42".to_string()]];
        let out = format_ascii_table(headers, &rows);
        assert!(out.contains("+------+-------+"));
        assert!(out.contains("| Name | Value |"));
        assert!(out.contains("| foo  | 42    |"));
        assert!(!out.ends_with('\n'));
    }

    #[test]
    fn format_ascii_table_multiple_rows_widths() {
        let headers = &["A", "BBB"];
        let rows = vec![
            vec!["1".to_string(), "22".to_string()],
            vec!["333".to_string(), "4".to_string()],
        ];
        let out = format_ascii_table(headers, &rows);
        // Column widths should fit the widest cell (header or data)
        assert!(out.contains("+-----+-----+")); // A=3, BBB=3 → width 3 each → ---+---
        assert!(out.contains("| A   | BBB |"));
        assert!(out.contains("| 1   | 22  |"));
        assert!(out.contains("| 333 | 4   |"));
    }

    #[test]
    fn format_ascii_table_no_trailing_newline() {
        let headers = &["X"];
        let rows = vec![vec!["y".to_string()]];
        let out = format_ascii_table(headers, &rows);
        assert!(!out.ends_with('\n'));
    }

    #[test]
    fn format_timestamp_basic() {
        // 86400 = 1 day
        assert_eq!(format_timestamp(86400), "1d 00h 00m 00s");
        // 3600 = 1 hour
        assert_eq!(format_timestamp(3600), "0d 01h 00m 00s");
        // 60 = 1 minute
        assert_eq!(format_timestamp(60), "0d 00h 01m 00s");
        // 1 = 1 second
        assert_eq!(format_timestamp(1), "0d 00h 00m 01s");
        // 90061 = 1d 1h 1m 1s
        assert_eq!(format_timestamp(90061), "1d 01h 01m 01s");
    }

    #[test]
    fn format_timestamp_zero() {
        assert_eq!(format_timestamp(0), "0d 00h 00m 00s");
    }
}
