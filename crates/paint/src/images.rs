// Ported from starfish-rs crates/paint/src/image_store.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
// Only the store: the engine reads and decodes the files.

use starfish_dom::NodeId;
use starfish_layout::ImageSizes;
use starfish_raster::Image;

/// An image in the `ImageStore` that gave this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageId(u32);

/// The images of a page, and which elements show them.
#[derive(Debug, Default)]
pub struct ImageStore {
    images: Vec<Image>,
    of_node: Vec<Option<ImageId>>,
}

impl ImageStore {
    pub fn new() -> ImageStore {
        ImageStore::default()
    }

    pub fn add(&mut self, image: Image) -> ImageId {
        let id = ImageId(u32::try_from(self.images.len()).expect("an image index fits in u32"));
        self.images.push(image);
        id
    }

    /// The `<img>` element `node` shows the image `id`. Others can show it, too.
    pub fn assign(&mut self, node: NodeId, id: ImageId) {
        if self.of_node.len() <= node.index() {
            self.of_node.resize(node.index() + 1, None);
        }
        self.of_node[node.index()] = Some(id);
    }

    /// `None` if the image of `node` is broken.
    pub fn of_node(&self, node: NodeId) -> Option<ImageId> {
        *self.of_node.get(node.index())?
    }

    pub fn get(&self, id: ImageId) -> &Image {
        &self.images[id.0 as usize]
    }

    /// The natural sizes, for layout.
    pub fn sizes(&self) -> ImageSizes {
        let mut sizes = ImageSizes::new();
        for (i, id) in self.of_node.iter().enumerate() {
            if let Some(id) = id {
                let image = self.get(*id);
                sizes.set(NodeId::from_index(i), image.width() as f32, image.height() as f32);
            }
        }
        sizes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elements_can_share_an_image() {
        let image = |width: u32| Image::new(width, 1, vec![0; width as usize * 4]).unwrap();
        let node = NodeId::from_index;
        let mut store = ImageStore::new();
        let (a, b) = (store.add(image(2)), store.add(image(3)));
        store.assign(node(5), b);
        store.assign(node(1), a);
        store.assign(node(7), b);
        assert_eq!([1, 5, 7, 6, 99].map(|n| store.of_node(node(n))), [Some(a), Some(b), Some(b), None, None]);
        assert_eq!((store.get(a).width(), store.get(b).width()), (2, 3));
        let sizes = store.sizes();
        assert_eq!([1, 5, 7, 6, 99].map(|n| sizes.get(node(n)).map(|s| s.0)), [Some(2.0), Some(3.0), Some(3.0), None, None]);
    }
}
