//! Motions use extended graphemes. The UI only sees UTF-16 offsets.
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub struct Buffer {
    text: String,
    bytes: Vec<usize>,
    units: Vec<usize>,
    lines: Vec<usize>,
}

impl Buffer {
    pub fn new(text: &str) -> Self {
        let mut b = Self {
            text: text.into(),
            lines: vec![0],
            ..Self::default()
        };
        let mut units = 0;
        for (byte, g) in text.grapheme_indices(true) {
            b.bytes.push(byte);
            b.units.push(units);
            units += g.encode_utf16().count();
            if g.ends_with('\n') {
                b.lines.push(b.units.len());
            }
        }
        b.bytes.push(text.len());
        b.units.push(units);
        b
    }

    pub fn len(&self) -> usize {
        self.units.len() - 1
    }
    pub fn unit(&self, i: usize) -> usize {
        self.units[i.min(self.len())]
    }
    pub fn index(&self, unit: usize) -> usize {
        self.units.partition_point(|x| *x <= unit).saturating_sub(1)
    }
    pub fn slice(&self, a: usize, b: usize) -> &str {
        &self.text[self.bytes[a]..self.bytes[b]]
    }
    pub fn row(&self, i: usize) -> usize {
        self.lines.partition_point(|x| *x <= i).saturating_sub(1)
    }
    pub fn start(&self, i: usize) -> usize {
        self.lines[self.row(i)]
    }
    pub fn end(&self, i: usize) -> usize {
        self.lines
            .get(self.row(i) + 1)
            .map_or(self.len(), |x| x - 1)
    }
    pub fn after(&self, i: usize) -> usize {
        (self.end(i) + 1).min(self.len())
    }
    pub fn last(&self, i: usize) -> usize {
        self.end(i).saturating_sub(1).max(self.start(i))
    }
    pub fn normal(&self, i: usize) -> usize {
        i.min(self.last(i))
    }

    fn class(&self, i: usize) -> u8 {
        if i >= self.len() {
            return 0;
        }
        let c = self.slice(i, i + 1).chars().next().unwrap();
        if c.is_whitespace() {
            0
        } else if c.is_alphanumeric() || c == '_' {
            1
        } else {
            2
        }
    }

    pub fn word(&self, i: usize, around: bool) -> (usize, usize) {
        let mut a = i;
        let mut z = i;
        let class = self.class(i);
        let start = self.start(i);
        let end = self.end(i);
        while a > start && self.class(a - 1) == class {
            a -= 1;
        }
        while z < end && self.class(z) == class {
            z += 1;
        }
        if around {
            let old_end = z;
            while z < end && self.class(z) == 0 {
                z += 1;
            }
            if old_end == z {
                while a > start && self.class(a - 1) == 0 {
                    a -= 1;
                }
            }
        }
        (a, z)
    }

    pub fn motion(
        &self,
        mut i: usize,
        key: &str,
        count: usize,
        column: &mut Option<usize>,
    ) -> Option<usize> {
        let n = count.max(1);
        let row = self.row(i);
        let old_column = column.take();
        match key {
            "j" | "k" => {
                let col = old_column.unwrap_or(i - self.start(i));
                *column = Some(col);
                let dest = if key == "j" {
                    (row + n).min(self.lines.len() - 1)
                } else {
                    row.saturating_sub(n)
                };
                let start = self.lines[dest];
                i = (start + col).min(self.last(start));
            }
            "gg" | "G" => {
                let dest = if key == "G" && count == 0 {
                    self.lines.len() - 1
                } else {
                    n - 1
                };
                i = self.lines[dest.min(self.lines.len() - 1)];
            }
            "0" => i = self.start(i),
            "^" => {
                i = self.start(i);
                while i < self.last(i) && self.class(i) == 0 {
                    i += 1;
                }
            }
            "$" => i = self.last(i),
            "h" => i = i.saturating_sub(n).max(self.start(i)),
            "l" => i = (i + n).min(self.end(i)),
            "w" | "e" | "b" => {
                for _ in 0..n {
                    let prev = i;
                    match key {
                        "w" => {
                            let kind = self.class(i);
                            while i < self.len() && self.class(i) == kind {
                                i += 1;
                            }
                            while i < self.len() && self.class(i) == 0 {
                                i += 1;
                            }
                        }
                        "b" => {
                            i = i.saturating_sub(1);
                            while i > 0 && self.class(i) == 0 {
                                i -= 1;
                            }
                            while i > 0 && self.class(i - 1) == self.class(i) {
                                i -= 1;
                            }
                        }
                        _ => {
                            i = (i + 1).min(self.len());
                            while i < self.len() && self.class(i) == 0 {
                                i += 1;
                            }
                            while i + 1 < self.len() && self.class(i) == self.class(i + 1) {
                                i += 1;
                            }
                        }
                    }
                    if prev == i {
                        break;
                    }
                }
            }
            _ => return None,
        }
        Some(i)
    }
}
