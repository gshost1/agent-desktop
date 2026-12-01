use super::literal;

#[derive(Default)]
pub(super) struct DeltaCap {
    lines: usize,
    chars: usize,
    omitted: [usize; 5],
    cut: bool,
}

impl DeltaCap {
    pub(super) fn accept(&mut self, text: &str, counts: [usize; 5]) -> bool {
        let lines = 1;
        let chars = text.lines().next().map_or(0, literal::width);
        if self.cut || self.lines + lines > 12 || self.chars + chars > 800 {
            self.cut = true;
            for (total, count) in self.omitted.iter_mut().zip(counts) {
                *total += count;
            }
            return false;
        }
        self.lines += lines;
        self.chars += chars;
        true
    }

    pub(super) fn summary(&self) -> Option<String> {
        let count = self.omitted.iter().sum::<usize>();
        let categories: Vec<_> = ["text", "added", "removed", "changed", "moved"]
            .into_iter()
            .zip(self.omitted)
            .filter(|(_, count)| *count != 0)
            .map(|(name, count)| format!("{count} {name}"))
            .collect();
        (count != 0).then(|| {
            format!(
                "… {} ({}): deskref snap",
                literal::count(count, "more change"),
                categories.join(", ")
            )
        })
    }
}

#[cfg(test)]
#[path = "delta_cap_tests.rs"]
mod tests;
