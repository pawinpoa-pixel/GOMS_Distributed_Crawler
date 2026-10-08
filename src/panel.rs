//! A fancier way to print `WebStats`: a colored box with a percentage bar
//! for every extension. Switch to it with `PANEL_STYLE` in `commands.rs`.

use colored::Colorize;

use crate::stats::WebStats;

/// Width of the panel on screen, in characters.
const PANEL_WIDTH: usize = 50;
/// Width of the bar showing each extension's share of the files.
const BAR_WIDTH: usize = 20;

/// Renders the stats as a panel: a blue title bar over a white box.
pub fn render(stats: &WebStats) -> String {
    let title = format!(" {:<width$}", "Crawl results", width = PANEL_WIDTH - 1);
    let mut lines = vec![
        title.bold().bright_white().on_blue().to_string(),
        boxed(String::new(), 0),
        summary("Files", stats.num_files as u64),
        summary("Extensions", stats.num_extensions as u64),
        summary("Words", stats.total_word_count),
        boxed(String::new(), 0),
    ];

    // Most common extensions first; ties in alphabetical order.
    let mut exts: Vec<(&String, &usize)> = stats.extension_counts.iter().collect();
    exts.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));

    for (ext, &count) in exts {
        let share = count as f64 / stats.num_files as f64;
        let bar = "█".repeat(((share * BAR_WIDTH as f64).round() as usize).max(1));
        let text = format!(
            "  {:<10}{:>7}  {:<bar_width$}{:>7}",
            ext.magenta().bold(),
            grouped(count as u64).bold(),
            bar.blue(),
            format!("{:.1}%", share * 100.0).dimmed(),
            bar_width = BAR_WIDTH,
        );
        lines.push(boxed(text, 2 + 10 + 7 + 2 + BAR_WIDTH + 7));
    }
    lines.push(boxed(String::new(), 0));

    lines.join("\n")
}

/// One "label ... number" line of the panel.
fn summary(label: &str, value: u64) -> String {
    let text = format!("  {:<12}{:>10}", label.dimmed(), grouped(value).bold());
    boxed(text, 2 + 12 + 10)
}

/// Pads a line that is `width` characters wide on screen to the panel's
/// width and gives it the panel's colors, so all lines form a neat box.
fn boxed(text: String, width: usize) -> String {
    let padded = format!("{text}{}", " ".repeat(PANEL_WIDTH.saturating_sub(width)));
    padded.black().on_bright_white().to_string()
}

/// `18262` -> `18,262`, for easier reading.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
