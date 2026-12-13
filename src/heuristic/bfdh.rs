use crate::model::{Placement, Problem, Solution};

struct Shelf {
    sheet_idx: usize,
    y: u32,
    h: u32,
    x_cursor: u32,
}

/// Multi-sheet BFDH: pieces sorted by height descending, each placed on the best-fit
/// (the least width waste) open shelf across all sheets. When nothing fits,
/// it opens a new shelf, then a new sheet. Each piece must fit on an empty
/// sheet in at least one allowed orientation.
pub fn bfdh_solve(problem: &Problem) -> Solution {
    let sw = problem.sheet.width;
    let sh = problem.sheet.height;

    let mut items = (0..problem.pieces.len())
        .map(|i| {
            let p = &problem.pieces[i];
            // Prefer the taller orientation for shelf packing, but only if it fits.
            // Compact input may already have put the long side along the height.
            let rotated_fits = p.height <= sw && p.width <= sh;
            if p.can_rotate && rotated_fits && (p.width > p.height || p.height > sh) {
                (i, p.height, p.width)
            } else {
                (i, p.width, p.height)
            }
        })
        .collect::<Vec<_>>();
    items.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.cmp(&a.1)));

    let mut placements: Vec<Placement> = Vec::with_capacity(items.len());
    let mut shelves: Vec<Shelf> = Vec::new();
    let mut sheet_y: Vec<u32> = vec![0];

    for &(orig_idx, pw, ph) in &items {
        let rotated = problem.pieces[orig_idx].can_rotate && problem.pieces[orig_idx].width != pw;

        let best_idx = shelves
            .iter()
            .enumerate()
            .filter(|(_, s)| ph <= s.h && s.x_cursor + pw <= sw)
            .min_by_key(|(_, s)| sw - s.x_cursor - pw)
            .map(|(i, _)| i);

        if let Some(idx) = best_idx {
            let s = &mut shelves[idx];
            placements.push(Placement { sheet_idx: s.sheet_idx, piece_idx: orig_idx, x: s.x_cursor, y: s.y, rotated });
            s.x_cursor += pw;
        } else {
            let target = sheet_y
                .iter()
                .enumerate()
                .find(|&(_, &y)| y + ph <= sh)
                .map(|(i, &y)| (i, y));
            let (sidx, shelf_y) = target.unwrap_or_else(|| {
                let sidx = sheet_y.len();
                sheet_y.push(0);
                (sidx, 0)
            });
            sheet_y[sidx] += ph;
            placements.push(Placement { sheet_idx: sidx, piece_idx: orig_idx, x: 0, y: shelf_y, rotated });
            shelves.push(Shelf { sheet_idx: sidx, y: shelf_y, h: ph, x_cursor: pw });
        }
    }

    Solution { placements, leftovers: vec![] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{expand::expand_problem, model::validate_solution, parser::compact::parse_problem};

    #[test]
    fn bfdh_uses_the_only_orientation_that_fits() {
        // Compact input normalizes rotatable pieces to portrait. Other callers
        // can supply the same piece in landscape orientation.
        let portrait = expand_problem(&parse_problem("100x60R::80x20").expect("valid case"));
        let mut landscape = portrait.clone();
        let piece = &mut landscape.pieces[0];
        std::mem::swap(&mut piece.width, &mut piece.height);

        for (problem, rotated) in [(portrait, true), (landscape, false)] {
            let sol = bfdh_solve(&problem);
            assert!(validate_solution(&problem, &sol).is_empty());
            assert_eq!(sol.sheets_used(), 1);
            assert_eq!(sol.placements.len(), 1);
            assert_eq!(sol.placements[0].rotated, rotated);
        }
    }

    #[test]
    fn bfdh_accounts_for_margins_and_kerf_when_choosing_orientation() {
        // The usable sheet is 90x50, just enough for two 60x23 pieces and a 4-unit cut.
        let problem = expand_problem(&parse_problem("100x60R:4,5:60x23/2").expect("valid case"));
        let sol = bfdh_solve(&problem);
        assert_eq!(sol.placements.len(), 2);
        assert_eq!(sol.sheets_used(), 1);
        assert!(validate_solution(&problem, &sol).is_empty());
    }
}
