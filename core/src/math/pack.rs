// packs blocks into columns in reading order

mod tuning {
    pub const COLUMN_PENALTY: f32 = 0.04;
    pub const EPSILON: f32 = 0.001;
}

// a column per block and the tallest column
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Packing {
    pub m_columns: usize,
    pub m_assigned: Vec<usize>,
    pub m_height: f32,
}

#[derive(Clone, Copy)]
struct Split {
    m_tallest: f32,
    m_squares: f32,
    m_start: usize,
}

pub fn columnCount(width: f32, block: f32, gap: f32, most: usize) -> usize {
    (((width + gap) / (block + gap)).floor().max(1.0) as usize).min(most)
}

// the column count with the best score up to the most
pub fn pack(heights: &[f32], most: usize, gap: f32) -> Packing {
    let most: usize = most.min(heights.len()).max(1);
    let mut best: Packing = partition(heights, 1, gap);
    let mut score: f32 = best.m_height;
    for columns in 2..=most {
        let packing: Packing = partition(heights, columns, gap);
        let candidate: f32 = packing.m_height * (1.0 + tuning::COLUMN_PENALTY * (most - columns) as f32);
        if candidate < score - tuning::EPSILON {
            score = candidate;
            best = packing;
        }
    }
    best
}

// the split into columns with the least tallest one then the most even
pub fn partition(heights: &[f32], columns: usize, gap: f32) -> Packing {
    let count: usize = heights.len();
    let mut prefix: Vec<f32> = vec![0.0; count + 1];
    for (index, height) in heights.iter().enumerate() {
        prefix[index + 1] = prefix[index] + height;
    }

    let span = |start: usize, end: usize| prefix[end] - prefix[start] + (end - 1 - start) as f32 * gap;
    if count == 0 {
        return Packing { m_columns: columns, ..Packing::default() };
    }

    if columns <= 1 {
        return Packing { m_columns: 1, m_assigned: vec![0; count], m_height: span(0, count) };
    }

    if columns >= count {
        let tallest: f32 = heights.iter().copied().fold(0.0, f32::max);
        return Packing { m_columns: columns, m_assigned: (0..count).collect(), m_height: tallest };
    }

    let first = |end: usize| {
        let height: f32 = if end == 0 { 0.0 } else { span(0, end) };
        Split { m_tallest: height, m_squares: height * height, m_start: 0 }
    };
    let mut table: Vec<Vec<Split>> = vec![(0..=count).map(first).collect()];
    for column in 1..columns {
        let previous: &[Split] = &table[column - 1];
        let mut row: Vec<Split> = vec![Split { m_tallest: 0.0, m_squares: 0.0, m_start: 0 }; count + 1];
        for (end, cell) in row.iter_mut().enumerate().skip(column + 1) {
            *cell = bestSplit(previous, column, end, span);
        }
        table.push(row);
    }

    let mut assigned: Vec<usize> = vec![0; count];
    let mut end: usize = count;
    for column in (0..columns).rev() {
        let start: usize = table[column][end].m_start;
        assigned[start..end].fill(column);

        end = start;
    }
    Packing { m_columns: columns, m_assigned: assigned, m_height: table[columns - 1][count].m_tallest }
}

// where the last column starts for the blocks up to the end
fn bestSplit(previous: &[Split], column: usize, end: usize, span: impl Fn(usize, usize) -> f32) -> Split {
    let mut best: Split = Split { m_tallest: f32::MAX, m_squares: f32::MAX, m_start: column };
    for (start, before) in previous.iter().enumerate().take(end).skip(column) {
        let last: f32 = span(start, end);
        let tallest: f32 = before.m_tallest.max(last);
        let squares: f32 = before.m_squares + last * last;
        let level: bool = tallest <= best.m_tallest + tuning::EPSILON && squares < best.m_squares - tuning::EPSILON;
        if tallest < best.m_tallest - tuning::EPSILON || level {
            best = Split { m_tallest: tallest, m_squares: squares, m_start: start };
        }
    }
    best
}
