//! The glTF file a model comes in: its chunks, its JSON document, and the numbers its
//! accessors hold.
//!
//! What a file states is held to bounds before it is followed. The JSON is weighed by what it
//! takes once read, the references the glTF library follows without looking are checked before
//! the library checks the others, and an accessor is read once for each way it is read,
//! however many primitives, morph targets, samplers and skins name it, all of them within one
//! number of bytes.

use std::borrow::Cow;
use std::collections::HashMap;
use std::mem::size_of;
use std::sync::Arc;

use base64::Engine;
use gltf::accessor::sparse::IndexType;
use gltf::accessor::{DataType, Dimensions, Item, Iter};
use gltf::animation::util::{MorphTargetWeights, Rotations};
use gltf::buffer::{Source, View};
use gltf::json::validation::Checked;
use gltf::json::{Root, deserialize};
use gltf::mesh::util::{ReadColors, ReadIndices, ReadJoints, ReadTexCoords, ReadWeights};
use gltf::{Accessor, Document, Semantic};

use super::asset::{AssetError, Path};
use super::math::{M4, V3};

/// The most elements (vertices, indices, morph offsets, animation keys, matrices) one model's
/// accessors may state together, checked before any is read, so a small file cannot ask for
/// an unbounded allocation (a sparse accessor of a huge count with no data behind it).
pub(crate) const MAX_ELEMENTS: usize = 16_000_000;

/// The most bytes the numbers read of one model take: what [`MAX_ELEMENTS`] colours do.
pub(crate) const NUMBER_BYTES: usize = 512 << 20;

/// The most bytes a model's JSON may take once read, an object counted as [`OBJECT_BYTES`] and
/// a value of a list or an object as [`VALUE_BYTES`].
pub(crate) const JSON_BYTES: usize = 256 << 20;
const OBJECT_BYTES: usize = 512;
const VALUE_BYTES: usize = 32;

/// A glTF file whose document has been checked.
pub(super) struct File<'a> {
    pub document: Document,
    /// The bytes of each buffer.
    buffers: Vec<Cow<'a, [u8]>>,
    /// What the JSON takes once read, as it was weighed.
    pub json_bytes: usize,
}

impl<'a> File<'a> {
    /// The file in `bytes` (binary glTF, or glTF JSON whose buffers are `data:` URIs).
    pub(super) fn open(bytes: &'a [u8]) -> Result<Self, AssetError> {
        let (json, blob) = chunks(bytes)?;
        let json_bytes = weigh(json);
        if json_bytes > JSON_BYTES {
            return Err(AssetError::TooLarge("its JSON"));
        }
        let mut root: Root =
            deserialize::from_slice(json).map_err(|e| AssetError::Document(e.to_string()))?;
        check_unvalidated(&mut root)?;
        let document =
            Document::from_json(root).map_err(|e| AssetError::Document(e.to_string()))?;
        let buffers = document
            .buffers()
            .map(|buffer| match buffer.source() {
                Source::Bin => Ok(Cow::Borrowed(blob.unwrap_or_default())),
                Source::Uri(uri) => data_uri(uri)
                    .map(Cow::Owned)
                    .ok_or(AssetError::ExternalBuffer),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let file = Self {
            document,
            buffers,
            json_bytes,
        };
        file.check_accessors()?;
        Ok(file)
    }

    /// The bytes of `view`; `None` past its buffer.
    pub(super) fn view(&self, view: &View<'_>) -> Option<&[u8]> {
        let start = view.offset();
        self.buffers
            .get(view.buffer().index())?
            .get(start..start.checked_add(view.length())?)
    }

    /// The bytes of every buffer together.
    pub(super) fn buffer_bytes(&self) -> usize {
        self.buffers.iter().map(|b| b.len()).sum()
    }

    /// Refuses a document whose accessors state more than [`MAX_ELEMENTS`] elements together,
    /// or whose accessor reaches past its buffer view or a view past its buffer, before
    /// anything is read.
    fn check_accessors(&self) -> Result<(), AssetError> {
        let mut total = 0usize;
        for accessor in self.document.accessors() {
            let count = accessor.count();
            if count == 0 {
                return Err(AssetError::Malformed("an accessor of no elements"));
            }
            total = total.saturating_add(count);
            if total > MAX_ELEMENTS {
                return Err(AssetError::TooManyElements(total));
            }
            let size = accessor.size();
            if let Some(view) = accessor.view()
                && !self.holds(&view, accessor.offset(), count, size)
            {
                return Err(AssetError::Malformed("an accessor past its buffer view"));
            }
            if let Some(sparse) = accessor.sparse() {
                let n = sparse.count();
                if n > count {
                    return Err(AssetError::Malformed(
                        "a sparse accessor of more values than elements",
                    ));
                }
                let indices = sparse.indices();
                let index_size = match indices.index_type() {
                    IndexType::U8 => 1,
                    IndexType::U16 => 2,
                    IndexType::U32 => 4,
                };
                let values = sparse.values();
                if !self.holds(&indices.view(), indices.offset(), n, index_size)
                    || !self.holds(&values.view(), values.offset(), n, size)
                {
                    return Err(AssetError::Malformed("a sparse accessor past its data"));
                }
            }
        }
        Ok(())
    }

    /// Whether `view` stands in its buffer and holds `count` elements of `size` bytes from
    /// `offset`, as far apart as it states. The library cuts each element out of the bytes to the
    /// next, so elements closer together than they are long are none it can read.
    fn holds(&self, view: &View<'_>, offset: usize, count: usize, size: usize) -> bool {
        let stride = view.stride().unwrap_or(size);
        let end = match count.checked_sub(1) {
            Some(before) => before
                .checked_mul(stride)
                .and_then(|v| v.checked_add(size))
                .and_then(|v| v.checked_add(offset)),
            None => Some(offset),
        };
        self.view(view).is_some() && stride >= size && end.is_some_and(|end| end <= view.length())
    }

    /// The elements of `a` as `T`; `None` where they are not of its size or not in the file.
    /// The library takes a sparse part to hold a value at least.
    fn items<T: Item>(&self, a: &Accessor<'_>) -> Option<Iter<'_, T>> {
        if a.size() != size_of::<T>() || a.sparse().is_some_and(|s| s.count() == 0) {
            return None;
        }
        Iter::new(a.clone(), |b| {
            self.buffers.get(b.index()).map(|data| &**data)
        })
    }
}

/// The JSON of the file in `bytes` and its binary chunk: a binary glTF's first two chunks of
/// those kinds, or `bytes` whole where they are no binary glTF.
fn chunks(bytes: &[u8]) -> Result<(&[u8], Option<&[u8]>), AssetError> {
    const JSON: u32 = u32::from_le_bytes(*b"JSON");
    const BIN: u32 = u32::from_le_bytes(*b"BIN\0");
    if !bytes.starts_with(b"glTF") {
        return Ok((bytes, None));
    }
    let word = |at: usize| -> Option<u32> {
        let four = bytes.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes(four.try_into().ok()?))
    };
    if word(4) != Some(2) {
        return Err(AssetError::Malformed("a binary glTF of another version"));
    }
    let cut = AssetError::Malformed("a binary glTF cut short");
    if word(8).is_none_or(|length| length as usize > bytes.len()) {
        return Err(cut);
    }
    let (mut json, mut blob) = (None, None);
    let mut at = 12;
    while let (Some(length), Some(kind)) = (word(at), word(at + 4)) {
        let start = at + 8;
        let end = start.checked_add(length as usize);
        let Some((end, data)) = end.and_then(|end| Some((end, bytes.get(start..end)?))) else {
            return Err(cut);
        };
        match kind {
            JSON if json.is_none() => json = Some(data),
            BIN if blob.is_none() => blob = Some(data),
            _ => {}
        }
        at = end;
    }
    let json = json.ok_or(AssetError::Malformed("a binary glTF without its JSON"))?;
    Ok((json, blob))
}

/// What `json` takes once read, counted from its marks before it is.
fn weigh(json: &[u8]) -> usize {
    json.iter().fold(0, |sum: usize, mark| {
        sum.saturating_add(match mark {
            b'{' => OBJECT_BYTES,
            b'[' | b',' => VALUE_BYTES,
            _ => 0,
        })
    })
}

/// Checks what the library follows without checking it: the positions a primitive names, which
/// it reads while it checks the document, and what an animation's channels name, which it never
/// checks. A mesh naming positions that are not there is refused, a channel that moves nothing
/// there is dropped.
fn check_unvalidated(root: &mut Root) -> Result<(), AssetError> {
    let accessors = root.accessors.len();
    let named = root
        .meshes
        .iter()
        .flat_map(|mesh| &mesh.primitives)
        .filter_map(|p| p.attributes.get(&Checked::Valid(Semantic::Positions)));
    if named.into_iter().any(|index| index.value() >= accessors) {
        return Err(AssetError::Malformed("a mesh of positions not in the file"));
    }
    let nodes = root.nodes.len();
    for animation in &mut root.animations {
        animation.channels.retain(|channel| {
            channel.target.node.value() < nodes && matches!(channel.target.path, Checked::Valid(_))
        });
    }
    Ok(())
}

/// The bytes of a base64 `data:` URI; `None` for any other URI.
pub(super) fn data_uri(uri: &str) -> Option<Vec<u8>> {
    let rest = uri.strip_prefix("data:")?;
    let (head, data) = rest.split_once(',')?;
    if !head.ends_with(";base64") {
        return None;
    }
    base64::engine::general_purpose::STANDARD.decode(data).ok()
}

/// What an accessor holds, `None` where it does not hold what it is read as.
type Read<T> = Result<Option<Arc<[T]>>, AssetError>;

/// The accessors read one way so far, by their index.
type Kept<T> = HashMap<usize, Arc<[T]>>;

/// The numbers read of a file: each accessor once for each way it is read, all of them within
/// [`NUMBER_BYTES`].
pub(super) struct Numbers<'a> {
    file: &'a File<'a>,
    left: usize,
    vectors: Kept<V3>,
    pairs: Kept<[f64; 2]>,
    colours: Kept<[f64; 4]>,
    joints: Kept<[u16; 4]>,
    weights: Kept<[f64; 4]>,
    indices: Kept<u32>,
    values: Kept<f64>,
    matrices: Kept<M4>,
}

/// Takes the bytes of `count` elements `T` out of `left`.
fn take<T>(left: &mut usize, count: usize) -> Result<(), AssetError> {
    let bytes = count.saturating_mul(size_of::<T>());
    *left = left
        .checked_sub(bytes)
        .ok_or(AssetError::TooLarge("its numbers"))?;
    Ok(())
}

/// What `items` gives for the accessor `a`, `width` to an element, kept in `kept` for the next
/// that names it.
fn once<T: Clone>(
    kept: &mut Kept<T>,
    left: &mut usize,
    (a, width): (&Accessor<'_>, usize),
    items: impl FnOnce() -> Option<Vec<T>>,
) -> Read<T> {
    if let Some(read) = kept.get(&a.index()) {
        return Ok(Some(Arc::clone(read)));
    }
    let before = *left;
    take::<T>(left, a.count().saturating_mul(width))?;
    let Some(read) = items() else {
        *left = before;
        return Ok(None);
    };
    let read: Arc<[T]> = read.into();
    kept.insert(a.index(), Arc::clone(&read));
    Ok(Some(read))
}

impl<'a> Numbers<'a> {
    pub(super) fn of(file: &'a File<'a>) -> Self {
        Self::within(file, NUMBER_BYTES)
    }

    /// The numbers of `file`, held to `bytes`.
    pub(super) fn within(file: &'a File<'a>, bytes: usize) -> Self {
        Self {
            file,
            left: bytes,
            vectors: HashMap::new(),
            pairs: HashMap::new(),
            colours: HashMap::new(),
            joints: HashMap::new(),
            weights: HashMap::new(),
            indices: HashMap::new(),
            values: HashMap::new(),
            matrices: HashMap::new(),
        }
    }

    /// The bytes not taken yet.
    pub(super) fn left(&self) -> usize {
        self.left
    }

    /// Counts `count` elements `T` a primitive makes of the numbers for itself.
    pub(super) fn made<T>(&mut self, count: usize) -> Result<(), AssetError> {
        take::<T>(&mut self.left, count)
    }

    /// Positions, normals and the offsets of morph targets.
    pub(super) fn vectors(&mut self, a: &Accessor<'_>) -> Read<V3> {
        let file = self.file;
        if (a.data_type(), a.dimensions()) != (DataType::F32, Dimensions::Vec3) {
            return Ok(None);
        }
        once(&mut self.vectors, &mut self.left, (a, 1), || {
            Some(file.items::<[f32; 3]>(a)?.map(V3::of).collect())
        })
    }

    /// Texture coordinates.
    pub(super) fn pairs(&mut self, a: &Accessor<'_>) -> Read<[f64; 2]> {
        let file = self.file;
        if a.dimensions() != Dimensions::Vec2 {
            return Ok(None);
        }
        once(&mut self.pairs, &mut self.left, (a, 1), || {
            let read = match a.data_type() {
                DataType::U8 => ReadTexCoords::U8(file.items(a)?),
                DataType::U16 => ReadTexCoords::U16(file.items(a)?),
                DataType::F32 => ReadTexCoords::F32(file.items(a)?),
                _ => return None,
            };
            Some(read.into_f32().map(|v| v.map(f64::from)).collect())
        })
    }

    /// Vertex colours, linear RGBA.
    pub(super) fn colours(&mut self, a: &Accessor<'_>) -> Read<[f64; 4]> {
        let file = self.file;
        once(&mut self.colours, &mut self.left, (a, 1), || {
            let read = match (a.data_type(), a.dimensions()) {
                (DataType::U8, Dimensions::Vec3) => ReadColors::RgbU8(file.items(a)?),
                (DataType::U16, Dimensions::Vec3) => ReadColors::RgbU16(file.items(a)?),
                (DataType::F32, Dimensions::Vec3) => ReadColors::RgbF32(file.items(a)?),
                (DataType::U8, Dimensions::Vec4) => ReadColors::RgbaU8(file.items(a)?),
                (DataType::U16, Dimensions::Vec4) => ReadColors::RgbaU16(file.items(a)?),
                (DataType::F32, Dimensions::Vec4) => ReadColors::RgbaF32(file.items(a)?),
                _ => return None,
            };
            Some(read.into_rgba_f32().map(|c| c.map(f64::from)).collect())
        })
    }

    /// The joints that move each vertex.
    pub(super) fn joints(&mut self, a: &Accessor<'_>) -> Read<[u16; 4]> {
        let file = self.file;
        if a.dimensions() != Dimensions::Vec4 {
            return Ok(None);
        }
        once(&mut self.joints, &mut self.left, (a, 1), || {
            let read = match a.data_type() {
                DataType::U8 => ReadJoints::U8(file.items(a)?),
                DataType::U16 => ReadJoints::U16(file.items(a)?),
                _ => return None,
            };
            Some(read.into_u16().collect())
        })
    }

    /// How much each joint moves each vertex.
    pub(super) fn weights(&mut self, a: &Accessor<'_>) -> Read<[f64; 4]> {
        let file = self.file;
        if a.dimensions() != Dimensions::Vec4 {
            return Ok(None);
        }
        once(&mut self.weights, &mut self.left, (a, 1), || {
            let read = match a.data_type() {
                DataType::U8 => ReadWeights::U8(file.items(a)?),
                DataType::U16 => ReadWeights::U16(file.items(a)?),
                DataType::F32 => ReadWeights::F32(file.items(a)?),
                _ => return None,
            };
            Some(read.into_f32().map(|w| w.map(f64::from)).collect())
        })
    }

    /// Vertex indices.
    pub(super) fn indices(&mut self, a: &Accessor<'_>) -> Read<u32> {
        let file = self.file;
        if a.dimensions() != Dimensions::Scalar {
            return Ok(None);
        }
        once(&mut self.indices, &mut self.left, (a, 1), || {
            let read = match a.data_type() {
                DataType::U8 => ReadIndices::U8(file.items(a)?),
                DataType::U16 => ReadIndices::U16(file.items(a)?),
                DataType::U32 => ReadIndices::U32(file.items(a)?),
                _ => return None,
            };
            Some(read.into_u32().collect())
        })
    }

    /// The key times of an animation's sampler.
    pub(super) fn times(&mut self, a: &Accessor<'_>) -> Read<f64> {
        let file = self.file;
        if (a.data_type(), a.dimensions()) != (DataType::F32, Dimensions::Scalar) {
            return Ok(None);
        }
        once(&mut self.values, &mut self.left, (a, 1), || {
            Some(file.items::<f32>(a)?.map(f64::from).collect())
        })
    }

    /// The values an animation's sampler gives `path`, flattened.
    pub(super) fn values(&mut self, a: &Accessor<'_>, path: Path) -> Read<f64> {
        let file = self.file;
        let (of, width) = match path {
            Path::Translation | Path::Scale => (Dimensions::Vec3, 3),
            Path::Rotation => (Dimensions::Vec4, 4),
            Path::Weights => (Dimensions::Scalar, 1),
        };
        if a.dimensions() != of || (width == 3 && a.data_type() != DataType::F32) {
            return Ok(None);
        }
        let kind = a.data_type();
        once(
            &mut self.values,
            &mut self.left,
            (a, width),
            || match path {
                Path::Translation | Path::Scale => {
                    let read = file.items::<[f32; 3]>(a)?;
                    Some(read.flat_map(|v| v.map(f64::from)).collect())
                }
                Path::Rotation => {
                    let read = match kind {
                        DataType::I8 => Rotations::I8(file.items(a)?),
                        DataType::U8 => Rotations::U8(file.items(a)?),
                        DataType::I16 => Rotations::I16(file.items(a)?),
                        DataType::U16 => Rotations::U16(file.items(a)?),
                        DataType::F32 => Rotations::F32(file.items(a)?),
                        DataType::U32 => return None,
                    };
                    Some(read.into_f32().flat_map(|v| v.map(f64::from)).collect())
                }
                Path::Weights => {
                    let read = match kind {
                        DataType::I8 => MorphTargetWeights::I8(file.items(a)?),
                        DataType::U8 => MorphTargetWeights::U8(file.items(a)?),
                        DataType::I16 => MorphTargetWeights::I16(file.items(a)?),
                        DataType::U16 => MorphTargetWeights::U16(file.items(a)?),
                        DataType::F32 => MorphTargetWeights::F32(file.items(a)?),
                        DataType::U32 => return None,
                    };
                    Some(read.into_f32().map(f64::from).collect())
                }
            },
        )
    }

    /// The matrices that undo a skin's joints.
    pub(super) fn matrices(&mut self, a: &Accessor<'_>) -> Read<M4> {
        let file = self.file;
        if (a.data_type(), a.dimensions()) != (DataType::F32, Dimensions::Mat4) {
            return Ok(None);
        }
        once(&mut self.matrices, &mut self.left, (a, 1), || {
            Some(
                file.items::<[[f32; 4]; 4]>(a)?
                    .map(M4::of_columns)
                    .collect(),
            )
        })
    }
}
