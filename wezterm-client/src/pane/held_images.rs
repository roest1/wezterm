//! What to draw when the server no longer has an image that we asked it for.
//!
//! The lines the server sends name their images only by hash; the pixels are
//! fetched after that. While a video plays, the server may have moved on to
//! another frame by then. Drawing the cells without an image would flash the
//! background, so they keep the image they already show until the next update.
use codec::SerializedImageCell;
use std::collections::HashMap;
use termwiz::image::ImageCell;
use termwiz::surface::Line;
use wezterm_term::StableRowIndex;

/// The images that could not be fetched, by the row they belong to
pub type MissingImages = HashMap<StableRowIndex, Vec<SerializedImageCell>>;

/// True if both draw the same part of an image in the same place of a cell.
/// The image itself is not compared: it is what changes from frame to frame.
fn is_same_place(shown: &ImageCell, missing: &SerializedImageCell) -> bool {
    shown.top_left() == missing.top_left
        && shown.bottom_right() == missing.bottom_right
        && shown.z_index() == missing.z_index
        && shown.padding()
            == (
                missing.padding_left,
                missing.padding_top,
                missing.padding_right,
                missing.padding_bottom,
            )
        && shown.image_id() == missing.image_id
        && shown.placement_id() == missing.placement_id
}

/// Attach to the cells of `line` that miss an image the one that `shown`,
/// the version of the line on screen, has in its place.
pub fn hold_shown_images(line: &mut Line, shown: &Line, missing: &[SerializedImageCell]) {
    if missing.is_empty() {
        return;
    }
    let shown_images: HashMap<usize, Vec<ImageCell>> = shown
        .visible_cells()
        .filter_map(|cell| {
            let images = cell.attrs().images()?;
            Some((cell.cell_index(), images))
        })
        .collect();
    if shown_images.is_empty() {
        return;
    }

    let cells = line.cells_mut_for_attr_changes_only();
    for image in missing {
        let held = shown_images
            .get(&image.cell_idx)
            .and_then(|images| images.iter().find(|shown| is_same_place(shown, image)));
        if let (Some(held), Some(cell)) = (held, cells.get_mut(image.cell_idx)) {
            cell.attrs_mut().attach_image(Box::new(held.clone()));
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::sync::Arc;
    use termwiz::cell::CellAttributes;
    use termwiz::image::{ImageData, ImageDataType, TextureCoordinate};
    use termwiz::surface::SEQ_ZERO;

    fn frame(shade: u8) -> Arc<ImageData> {
        Arc::new(ImageData::with_data(ImageDataType::new_single_frame(
            1,
            1,
            vec![shade, shade, shade, 0xff],
        )))
    }

    fn line_with(image: Option<&Arc<ImageData>>) -> Line {
        let mut line = Line::from_text("ab", &CellAttributes::default(), SEQ_ZERO, None);
        if let Some(image) = image {
            let cell = &mut line.cells_mut_for_attr_changes_only()[1];
            cell.attrs_mut().set_image(Box::new(ImageCell::new(
                TextureCoordinate::new_f32(0., 0.),
                TextureCoordinate::new_f32(1., 0.5),
                Arc::clone(image),
            )));
        }
        line
    }

    fn missing(bottom: f32) -> SerializedImageCell {
        SerializedImageCell {
            line_idx: 0,
            cell_idx: 1,
            top_left: TextureCoordinate::new_f32(0., 0.),
            bottom_right: TextureCoordinate::new_f32(1., bottom),
            data_hash: [0; 32],
            z_index: 0,
            padding_left: 0,
            padding_top: 0,
            padding_right: 0,
            padding_bottom: 0,
            image_id: None,
            placement_id: None,
        }
    }

    fn shown_hash(line: &Line) -> Option<[u8; 32]> {
        let images = line.get_cell(1)?.attrs().images()?;
        Some(images[0].image_data().hash())
    }

    #[test]
    fn keeps_the_frame_on_screen() {
        let old = frame(1);
        let mut line = line_with(None);
        hold_shown_images(&mut line, &line_with(Some(&old)), &[missing(0.5)]);
        assert_eq!(shown_hash(&line), Some(old.hash()));
    }

    #[test]
    fn does_not_bring_back_an_image_that_was_removed() {
        let mut line = line_with(None);
        hold_shown_images(&mut line, &line_with(Some(&frame(1))), &[]);
        assert_eq!(shown_hash(&line), None);
    }

    #[test]
    fn does_not_mix_in_another_part_of_an_image() {
        let mut line = line_with(None);
        hold_shown_images(&mut line, &line_with(Some(&frame(1))), &[missing(1.0)]);
        assert_eq!(shown_hash(&line), None);
    }
}
