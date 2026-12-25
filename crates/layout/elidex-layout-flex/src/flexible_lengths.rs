//! Resolving flexible lengths (CSS Flexbox 1 §9.7, `#resolve-flexible-lengths`).

use super::FlexItem;

/// Set the used main size (`final_main`) of the items of one line, by the steps of §9.7.
///
/// Sizes are content-box sizes. A gap between two items takes space like a fixed-size margin
/// (CSS Gaps 1 §2), so the gaps count in every sum of outer sizes.
// Finite `f32` factors and sizes may overflow when added or multiplied, so the arithmetic is
// in `f64` and only the used size is narrowed.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::too_many_lines // one function, in the order of the steps
)]
pub(crate) fn resolve_flexible_lengths(items: &mut [FlexItem], container_main: f32, gap_main: f32) {
    let container_main = f64::from(container_main);
    let gaps = f64::from(gap_main) * items.len().saturating_sub(1) as f64;
    let edges = |item: &FlexItem| f64::from(item.pb_main) + f64::from(item.margin_main);

    // Step 1: determine the used flex factor.
    let hypothetical: f64 = items
        .iter()
        .map(|item| f64::from(item.hypo_main) + edges(item))
        .sum();
    let grows = hypothetical + gaps < container_main;
    let factor = |item: &FlexItem| f64::from(if grows { item.grow } else { item.shrink });

    // Step 2: each target main size is the flex base size, and no item is frozen.
    let mut targets: Vec<f64> = items
        .iter()
        .map(|item| f64::from(item.flex_base_size))
        .collect();
    let mut frozen = vec![false; items.len()];

    // Step 3: size inflexible items.
    for ((item, target), frozen) in items.iter().zip(&mut targets).zip(&mut frozen) {
        let inflexible = factor(item) == 0.0
            || if grows {
                item.flex_base_size > item.hypo_main
            } else {
                item.flex_base_size < item.hypo_main
            };
        if inflexible {
            *target = f64::from(item.hypo_main);
            *frozen = true;
        }
    }

    // Step 4: calculate the free space. A frozen item counts with its target size, another one
    // with its flex base size.
    let free_space = |targets: &[f64], frozen: &[bool]| {
        let outer: f64 = items
            .iter()
            .zip(targets)
            .zip(frozen)
            .map(|((item, &target), &frozen)| {
                let size = if frozen {
                    target
                } else {
                    f64::from(item.flex_base_size)
                };
                size + edges(item)
            })
            .sum();
        container_main - gaps - outer
    };
    let initial_free_space = free_space(&targets, &frozen);

    // Step 5: loop. Step 5.1: exit when all the items are frozen. Each round freezes at least
    // one item (step 5.5), so there are not more rounds than items.
    while frozen.contains(&false) {
        // Step 5.2: the remaining free space, limited for factors with a sum below 1.
        let mut remaining = free_space(&targets, &frozen);
        let unfrozen = || {
            items
                .iter()
                .zip(&frozen)
                .filter_map(|(item, &frozen)| (!frozen).then_some(item))
        };
        let factors: f64 = unfrozen().map(factor).sum();
        if factors < 1.0 {
            let scaled = initial_free_space * factors;
            if scaled.abs() < remaining.abs() {
                remaining = scaled;
            }
        }

        // Step 5.3: distribute the remaining free space. A remaining space of zero is shared
        // too: an item unfrozen since an earlier round (max 400 beside a base of 200 in 600)
        // then has its flex base size, as it counts in step 5.2, not that round's target.
        // The scaled flex shrink factor uses the inner flex base size. That is not negative
        // here: step 3 froze the items with a base size below the hypothetical size.
        let weight = |item: &FlexItem| {
            if grows {
                factor(item)
            } else {
                factor(item) * f64::from(item.flex_base_size)
            }
        };
        let weights: f64 = unfrozen().map(weight).sum();
        for ((item, target), &frozen) in items.iter().zip(&mut targets).zip(&frozen) {
            if frozen {
                continue;
            }
            // All the scaled factors are zero if all the base sizes are.
            let ratio = if weights > 0.0 {
                weight(item) / weights
            } else {
                0.0
            };
            let base = f64::from(item.flex_base_size);
            *target = if grows {
                base + remaining * ratio
            } else {
                base - remaining.abs() * ratio
            };
        }

        // Step 5.4: fix min/max violations. The minimum wins over the maximum, and the content
        // box is not smaller than zero.
        let mut violations = vec![0.0_f64; items.len()];
        for (((item, target), violation), &frozen) in items
            .iter()
            .zip(&mut targets)
            .zip(&mut violations)
            .zip(&frozen)
        {
            if frozen {
                continue;
            }
            let clamped = target
                .min(f64::from(item.max_main))
                .max(f64::from(item.min_main))
                .max(0.0);
            *violation = clamped - *target;
            *target = clamped;
        }

        // Step 5.5: freeze over-flexed items. Rounding does not stop the progress: a sum above
        // zero has a term above zero (and the same below zero), so a total that rounding left
        // tiny still freezes the items on its side. A total of exactly zero freezes all.
        let total: f64 = violations.iter().sum();
        for (frozen, &violation) in frozen.iter_mut().zip(&violations) {
            *frozen |= if total > 0.0 {
                violation > 0.0
            } else if total < 0.0 {
                violation < 0.0
            } else {
                true
            };
        }
    }

    // Step 6: the used main sizes are the target main sizes.
    for (item, target) in items.iter_mut().zip(targets) {
        item.final_main = target.min(f64::from(f32::MAX)) as f32;
    }
}
