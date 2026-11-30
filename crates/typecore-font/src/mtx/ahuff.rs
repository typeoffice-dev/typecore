//! The adaptive Huffman trees LZCOMP reads its symbols through (the sample code's
//! `AHUFF`): a sibling-ordered tree whose node weights count the symbols read, so the
//! tree the decoder grows is the tree the encoder grew.

use super::MtxError;
use super::bits::BitReader;

const ROOT: usize = 1;

#[derive(Clone, Copy, Default)]
struct Node {
    up: usize,
    left: usize,
    right: usize,
    /// The symbol a leaf stands for; `None` for an internal node.
    code: Option<u16>,
    weight: u64,
}

pub(super) struct Ahuff {
    tree: Vec<Node>,
    /// The node index of each symbol's leaf.
    symbol_index: Vec<usize>,
}

impl Ahuff {
    /// A tree over the symbols `0..range`, weighted as the sample code's constructor
    /// leaves it.
    pub(super) fn new(range: usize) -> Self {
        let mut tree = vec![Node::default(); 2 * range];
        for (i, node) in tree.iter_mut().enumerate().skip(2) {
            node.up = i / 2;
            node.weight = 1;
        }
        for (i, node) in tree.iter_mut().enumerate().take(range).skip(ROOT) {
            node.left = 2 * i;
            node.right = 2 * i + 1;
        }
        let mut symbol_index = vec![0; range];
        for i in 0..range {
            tree[range + i].code = u16::try_from(i).ok();
            symbol_index[i] = range + i;
        }
        // Internal nodes sum their children; children always have the larger index.
        for i in (ROOT..range).rev() {
            tree[i].weight = tree[2 * i].weight + tree[2 * i + 1].weight;
        }
        let mut ahuff = Self { tree, symbol_index };
        if range > 256 && range < 512 {
            // LZCOMP's symbol tree: favour the first two copy symbols and the single
            // byte copies, the three highest symbols.
            ahuff.update_weight(ahuff.symbol_index[256]);
            ahuff.update_weight(ahuff.symbol_index[257]);
            for _ in 0..12 {
                ahuff.update_weight(ahuff.symbol_index[range - 3]);
            }
            for _ in 0..6 {
                ahuff.update_weight(ahuff.symbol_index[range - 2]);
            }
        } else {
            for _ in 0..2 {
                for i in 0..range {
                    ahuff.update_weight(ahuff.symbol_index[i]);
                }
            }
        }
        ahuff
    }

    pub(super) fn read_symbol(&mut self, bits: &mut BitReader<'_>) -> Result<u16, MtxError> {
        let mut a = ROOT;
        loop {
            a = if bits.bit()? {
                self.tree[a].right
            } else {
                self.tree[a].left
            };
            if let Some(symbol) = self.tree.get(a).ok_or(MtxError::Malformed("tree"))?.code {
                self.update_weight(a);
                return Ok(symbol);
            }
        }
    }

    /// Adds one to the weight of node `a` and its ancestors, swapping a node with the
    /// first of the run of equal weight before it so the siblings stay in order.
    fn update_weight(&mut self, mut a: usize) {
        while a != ROOT {
            let weight = self.tree[a].weight;
            let mut b = a - 1;
            if self.tree[b].weight == weight {
                while b > ROOT && self.tree[b - 1].weight == weight {
                    b -= 1;
                }
                if b > ROOT {
                    self.swap_nodes(a, b);
                    a = b;
                }
            }
            self.tree[a].weight = weight + 1;
            a = self.tree[a].up;
        }
        self.tree[ROOT].weight += 1;
    }

    fn swap_nodes(&mut self, a: usize, b: usize) {
        let (up_a, up_b) = (self.tree[a].up, self.tree[b].up);
        self.tree.swap(a, b);
        self.tree[a].up = up_a;
        self.tree[b].up = up_b;
        for node in [a, b] {
            match self.tree[node].code {
                None => {
                    let (left, right) = (self.tree[node].left, self.tree[node].right);
                    self.tree[left].up = node;
                    self.tree[right].up = node;
                }
                Some(code) => self.symbol_index[usize::from(code)] = node,
            }
        }
    }
}
