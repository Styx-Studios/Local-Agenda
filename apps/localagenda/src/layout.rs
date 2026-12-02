//! Pure layout rule of the time grid: how overlapping events share a day column. No UI here.

/// Where one event sits in a day column: column `col` of `cols` side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    /// Index into the input slice.
    pub index: usize,
    pub col: usize,
    pub cols: usize,
}

/// Places events (start and end, in minutes of the day) so that overlapping ones sit side by side.
/// Events that chain through overlaps share one cluster and one column count; a gap starts over.
/// The result is in input order.
pub fn cascade(spans: &[(i32, i32)]) -> Vec<Placed> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by_key(|&i| (spans[i].0, std::cmp::Reverse(spans[i].1), i));
    let mut placed: Vec<Placed> = Vec::with_capacity(spans.len());
    let mut cluster_first = 0; // position in `placed` where the open cluster starts
    let mut column_ends: Vec<i32> = Vec::new();
    let mut cluster_end = i32::MIN;
    for i in order {
        let (start, end) = spans[i];
        if start >= cluster_end {
            finish(&mut placed[cluster_first..], column_ends.len());
            cluster_first = placed.len();
            column_ends.clear();
        }
        let col = column_ends.iter().position(|&e| e <= start).unwrap_or(column_ends.len());
        match column_ends.get_mut(col) {
            Some(slot) => *slot = end,
            None => column_ends.push(end),
        }
        cluster_end = if cluster_first == placed.len() { end } else { cluster_end.max(end) };
        placed.push(Placed { index: i, col, cols: 1 });
    }
    finish(&mut placed[cluster_first..], column_ends.len());
    placed.sort_by_key(|p| p.index);
    placed
}

fn finish(cluster: &mut [Placed], cols: usize) {
    for p in cluster {
        p.cols = cols.max(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disjoint_events_take_the_whole_width() {
        let p = cascade(&[(60, 120), (120, 180)]);
        assert!(p.iter().all(|x| x.col == 0 && x.cols == 1));
    }

    #[test]
    fn overlapping_events_share_the_width() {
        let p = cascade(&[(60, 180), (90, 120), (100, 150)]);
        assert_eq!(p.iter().map(|x| x.cols).collect::<Vec<_>>(), vec![3, 3, 3]);
        assert_eq!(p.iter().map(|x| x.col).collect::<Vec<_>>(), vec![0, 1, 2]);
    }

    #[test]
    fn a_gap_starts_a_new_cluster_and_columns_are_reused() {
        let p = cascade(&[(0, 60), (30, 90), (200, 260), (60, 120)]);
        // 0-60 and 30-90 overlap; 60-120 overlaps 30-90 and reuses column 0.
        assert_eq!((p[0].col, p[0].cols), (0, 2));
        assert_eq!((p[1].col, p[1].cols), (1, 2));
        assert_eq!((p[3].col, p[3].cols), (0, 2));
        assert_eq!((p[2].col, p[2].cols), (0, 1));
    }

    #[test]
    fn nothing_in_nothing_out() {
        assert!(cascade(&[]).is_empty());
    }
}
