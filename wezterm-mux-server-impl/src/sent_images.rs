//! Lines are sent with only the hash of their images, and the client asks for
//! the pixels once it has the lines. By then a video may have replaced the
//! image in the terminal, so what was sent lately is kept for that request.
use std::collections::VecDeque;
use std::sync::Arc;
use termwiz::image::ImageData;
use termwiz::surface::Line;

/// Half a second of a 30 fps video: longer than the round trip of most links,
/// and short enough that a slower one skips frames rather than lag behind.
const MAX_IMAGES: usize = 16;
/// Encoded images are normally held on disk and count as 0 here; this is
/// for decoded ones, which take several MB each.
const MAX_BYTES: usize = 64 * 1024 * 1024;

#[derive(Default, Debug)]
pub(crate) struct SentImages {
    /// The most recently sent is last
    images: VecDeque<Arc<ImageData>>,
}

impl SentImages {
    pub fn remember<'a>(&mut self, lines: impl Iterator<Item = &'a Line>) {
        for line in lines {
            for cell in line.visible_cells() {
                for image in cell.attrs().images().unwrap_or_default() {
                    self.push(image.image_data());
                }
            }
        }
    }

    pub fn get(&self, hash: &[u8; 32]) -> Option<Arc<ImageData>> {
        self.images
            .iter()
            .find(|image| image.hash() == *hash)
            .map(Arc::clone)
    }

    fn push(&mut self, image: &Arc<ImageData>) {
        // Neighboring cells nearly always share their image
        if self.images.back().is_some_and(|last| last == image) {
            return;
        }
        self.images.retain(|other| other != image);
        self.images.push_back(Arc::clone(image));

        let mut bytes: usize = self.images.iter().map(|image| image.len()).sum();
        while self.images.len() > 1 && (self.images.len() > MAX_IMAGES || bytes > MAX_BYTES) {
            if let Some(oldest) = self.images.pop_front() {
                bytes -= oldest.len();
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use termwiz::cell::CellAttributes;
    use termwiz::image::{ImageCell, ImageDataType, TextureCoordinate};
    use termwiz::surface::SEQ_ZERO;

    fn image(shade: u8, pixels: u32) -> Arc<ImageData> {
        let data = vec![shade; pixels as usize * 4];
        Arc::new(ImageData::with_data(ImageDataType::new_single_frame(
            pixels, 1, data,
        )))
    }

    fn line_with(image: &Arc<ImageData>) -> Line {
        let mut line = Line::from_text("ab", &CellAttributes::default(), SEQ_ZERO, None);
        for cell in line.cells_mut_for_attr_changes_only() {
            cell.attrs_mut().set_image(Box::new(ImageCell::new(
                TextureCoordinate::new_f32(0., 0.),
                TextureCoordinate::new_f32(1., 1.),
                Arc::clone(image),
            )));
        }
        line
    }

    #[test]
    fn has_a_frame_the_terminal_replaced() {
        let (first, second) = (image(1, 1), image(2, 1));
        let mut sent = SentImages::default();
        sent.remember([line_with(&first)].iter());
        sent.remember([line_with(&second)].iter());
        assert_eq!(sent.get(&first.hash()), Some(first));
        assert_eq!(sent.get(&second.hash()), Some(second));
        assert_eq!(sent.get(&[0; 32]), None);
    }

    #[test]
    fn forgets_the_oldest_frames() {
        let mut sent = SentImages::default();
        let frames: Vec<_> = (0..=MAX_IMAGES as u8).map(|n| image(n, 1)).collect();
        sent.remember(frames.iter().map(line_with).collect::<Vec<_>>().iter());
        assert_eq!(sent.images.len(), MAX_IMAGES);
        assert_eq!(sent.get(&frames[0].hash()), None);
        assert!(sent.get(&frames[MAX_IMAGES].hash()).is_some());
    }

    #[test]
    fn limits_the_memory_of_decoded_frames() {
        let pixels = (MAX_BYTES / 4 / 2) as u32;
        let frames: Vec<_> = (0..4).map(|n| image(n, pixels)).collect();
        let mut sent = SentImages::default();
        sent.remember(frames.iter().map(line_with).collect::<Vec<_>>().iter());
        assert_eq!(sent.images.len(), 2);
    }
}
