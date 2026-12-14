#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub photo_index: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rotated: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub placements: Vec<Placement>,
    pub page_count: usize,
    pub per_page: usize,
}

#[derive(Clone, Copy)]
pub struct PackingConfig {
    pub page_width: f64,
    pub page_height: f64,
    pub photo_width: f64,
    pub photo_height: f64,
    pub margin: f64,
    pub gap: f64,
}

pub fn should_rotate_photo(
    source_width: u32,
    source_height: u32,
    target_width: f64,
    target_height: f64,
) -> bool {
    source_width != source_height
        && target_width != target_height
        && (source_width > source_height) != (target_width > target_height)
}

pub fn plan_layout(
    copies: &[u32],
    rotate_photos: &[bool],
    config: PackingConfig,
) -> Result<Layout, String> {
    let PackingConfig {
        page_width,
        page_height,
        photo_width,
        photo_height,
        margin,
        gap,
    } = config;
    if [page_width, page_height, photo_width, photo_height]
        .iter()
        .any(|value| !value.is_finite() || *value <= 0.0)
        || !margin.is_finite()
        || !gap.is_finite()
        || margin < 0.0
        || gap < 0.0
    {
        return Err(
            "Page, photo, margin, and gap dimensions must be valid positive values.".to_owned(),
        );
    }

    let available_width = page_width - margin * 2.0;
    let available_height = page_height - margin * 2.0;
    let (per_page, item_width, item_height) = grid_capacity(
        available_width,
        available_height,
        photo_width,
        photo_height,
        gap,
    )
    .ok_or_else(|| "A photo does not fit inside the printable page area.".to_owned())?;

    if copies.len() != rotate_photos.len() {
        return Err("Each photo needs one rotation setting.".to_owned());
    }

    let mut placements = Vec::new();
    for (photo_index, &count) in copies.iter().enumerate() {
        for _ in 0..count {
            let position = placements.len() % per_page;
            let columns = columns_that_fit(available_width, item_width, gap).max(1);
            let row = position / columns;
            let column = position % columns;
            placements.push(Placement {
                photo_index,
                x: column as f64 * (item_width + gap),
                y: row as f64 * (item_height + gap),
                width: item_width,
                height: item_height,
                rotated: rotate_photos[photo_index],
            });
        }
    }
    let page_count = placements.len().div_ceil(per_page);
    Ok(Layout {
        placements,
        page_count,
        per_page,
    })
}

fn grid_capacity(
    width: f64,
    height: f64,
    item_width: f64,
    item_height: f64,
    gap: f64,
) -> Option<(usize, f64, f64)> {
    let columns = columns_that_fit(width, item_width, gap);
    let rows = columns_that_fit(height, item_height, gap);
    (columns > 0 && rows > 0).then_some((columns * rows, item_width, item_height))
}

fn columns_that_fit(available: f64, item: f64, gap: f64) -> usize {
    if available < item {
        0
    } else {
        ((available + gap) / (item + gap)).floor() as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_without_overlap_and_respects_margins() {
        let layout = plan_layout(
            &[7],
            &[false],
            PackingConfig {
                page_width: 80.0,
                page_height: 80.0,
                photo_width: 30.0,
                photo_height: 20.0,
                margin: 5.0,
                gap: 2.0,
            },
        )
        .unwrap();
        assert_eq!(layout.per_page, 6);
        assert_eq!(layout.page_count, 2);
        for (index, current) in layout.placements.iter().enumerate() {
            assert!(current.x >= 0.0 && current.y >= 0.0);
            assert!(current.x + current.width <= 70.0);
            assert!(current.y + current.height <= 70.0);
            for other_index in index + 1..layout.placements.len() {
                if index / layout.per_page != other_index / layout.per_page {
                    continue;
                }
                let other = &layout.placements[other_index];
                assert!(
                    current.x + current.width <= other.x
                        || other.x + other.width <= current.x
                        || current.y + current.height <= other.y
                        || other.y + other.height <= current.y
                );
            }
        }
    }

    #[test]
    fn rotation_matches_each_photo_to_the_target_orientation() {
        let layout = plan_layout(
            &[1, 1],
            &[true, false],
            PackingConfig {
                page_width: 100.0,
                page_height: 70.0,
                photo_width: 20.0,
                photo_height: 40.0,
                margin: 0.0,
                gap: 0.0,
            },
        )
        .unwrap();
        assert_eq!(layout.per_page, 5);
        assert!(layout.placements[0].rotated);
        assert!(!layout.placements[1].rotated);
        assert!(
            layout
                .placements
                .iter()
                .all(|placement| placement.width == 20.0 && placement.height == 40.0)
        );
    }

    #[test]
    fn square_source_or_target_does_not_rotate() {
        assert!(!should_rotate_photo(10, 10, 20.0, 40.0));
        assert!(!should_rotate_photo(40, 20, 30.0, 30.0));
        assert!(should_rotate_photo(40, 20, 20.0, 40.0));
    }

    #[test]
    fn requires_rotation_metadata_for_every_photo() {
        let config = PackingConfig {
            page_width: 100.0,
            page_height: 100.0,
            photo_width: 20.0,
            photo_height: 20.0,
            margin: 0.0,
            gap: 0.0,
        };
        assert!(plan_layout(&[1], &[], config).is_err());
    }

    #[test]
    fn rejects_photo_larger_than_printable_area() {
        let config = PackingConfig {
            page_width: 40.0,
            page_height: 40.0,
            photo_width: 50.0,
            photo_height: 50.0,
            margin: 5.0,
            gap: 0.0,
        };
        assert!(plan_layout(&[1], &[false], config).is_err());
    }

    #[test]
    fn reports_empty_layout_for_zero_copies() {
        let layout = plan_layout(
            &[0],
            &[false],
            PackingConfig {
                page_width: 100.0,
                page_height: 100.0,
                photo_width: 20.0,
                photo_height: 20.0,
                margin: 0.0,
                gap: 0.0,
            },
        )
        .unwrap();
        assert!(layout.placements.is_empty());
        assert_eq!(layout.page_count, 0);
    }
}
