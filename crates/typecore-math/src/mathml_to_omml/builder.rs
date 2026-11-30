// Derived from deckmint (https://github.com/rebo/deckmint, commit
// 12fb82b3a1ff35d92f4b82e3aa3f4643ef360160), Copyright (c) 2026 deckmint
// contributors, MIT License. See LICENSE-deckmint.

//! The stack of open frames the reader's events drive.

use super::*;

pub(super) struct Builder {
    stack: Vec<Frame>,
}

impl Builder {
    pub(super) fn new() -> Self {
        Builder {
            // Start with a synthetic Math frame as root collector
            stack: vec![Frame::Math(Vec::new())],
        }
    }

    pub(super) fn start_element(&mut self, name: &str, attrs: Attrs) {
        // If inside an ignored element, just increment depth
        if let Some(Frame::Ignored(depth)) = self.stack.last_mut() {
            *depth += 1;
            return;
        }
        // Semantics is a pass-through container (SKIPPED in the Python
        // code): no frame is pushed and its children go to the current
        // parent.
        if name == "semantics" {
            return;
        }
        if let Some(kind) = RunKind::for_element(name) {
            self.stack.push(Frame::Token(kind, String::new(), attrs));
            return;
        }
        let frame = match name {
            "math" => Frame::Math(Vec::new()),
            "mrow" => Frame::Row(Vec::new()),
            "mfrac" => Frame::Frac(Vec::new(), attrs),
            "msqrt" => Frame::Sqrt(Vec::new()),
            "mroot" => Frame::Root(Vec::new()),
            "msub" => Frame::Sub(Vec::new()),
            "msup" => Frame::Sup(Vec::new()),
            "msubsup" => Frame::SubSup(Vec::new()),
            "munder" => Frame::Under(Vec::new()),
            "mover" => Frame::Over(Vec::new(), attrs),
            "munderover" => Frame::UnderOver(Vec::new()),
            "mfenced" => Frame::Fenced(Vec::new(), attrs),
            "mstyle" => Frame::Style(Vec::new()),
            "mpadded" => Frame::Padded(Vec::new()),
            "mphantom" => Frame::Phantom(Vec::new()),
            "menclose" => Frame::Enclose(Vec::new()),
            "mtable" => Frame::Table(Vec::new()),
            "mtr" | "mlabeledtr" => Frame::TableRow(Vec::new()),
            "mtd" => Frame::TableData(Vec::new()),
            "maction" => Frame::Action(Vec::new(), attrs),
            "mmultiscripts" => Frame::MultiScripts(Vec::new(), None),
            "mprescripts" => Frame::PreScripts,
            "none" => Frame::None_,
            // annotation, annotation-xml and unknown elements: ignored for
            // resilience.
            _ => Frame::Ignored(1),
        };
        self.stack.push(frame);
    }

    pub(super) fn end_element(&mut self, name: &str) -> Result<(), MathError> {
        // semantics is a skipped element: no frame was pushed for it
        if name == "semantics" {
            return Ok(());
        }

        // If inside an ignored block, just decrement
        if let Some(Frame::Ignored(depth)) = self.stack.last_mut() {
            *depth -= 1;
            if *depth == 0 {
                self.stack.pop();
            }
            return Ok(());
        }

        let frame = self
            .stack
            .pop()
            .ok_or_else(|| structure(format!("unexpected closing tag: {name}")))?;

        let node = match frame {
            Frame::Ignored(_) => return Ok(()),
            // The document's `<math>` closed into the synthetic root: the
            // root adopts its children, so the output carries one
            // `<m:oMath>` rather than one nested in another.
            Frame::Math(children) if self.stack.len() == 1 => {
                if let Some(Frame::Math(root)) = self.stack.last_mut() {
                    root.extend(children);
                }
                return Ok(());
            }
            Frame::PreScripts => return self.mark_prescripts(),
            Frame::TableRow(cells) => return self.push_table_row(cells),
            Frame::TableData(children) => return self.push_table_cell(children),
            other => finish_frame(other)?,
        };

        // Push the finished node onto the parent frame
        self.push_child(node)
    }

    /// `<mprescripts/>` closed: the following scripts of the parent
    /// `<mmultiscripts>` are prescripts.
    pub(super) fn mark_prescripts(&mut self) -> Result<(), MathError> {
        if let Some(Frame::MultiScripts(_, prescripts)) = self.stack.last_mut() {
            if prescripts.is_some() {
                return Err(structure("multiple <mprescripts/>".into()));
            }
            *prescripts = Some(Vec::new());
        }
        Ok(())
    }

    pub(super) fn push_table_row(&mut self, cells: Vec<OmmlNode>) -> Result<(), MathError> {
        if let Some(Frame::Table(rows)) = self.stack.last_mut() {
            rows.push(cells);
            return Ok(());
        }
        Err(structure("mtr outside mtable".into()))
    }

    pub(super) fn push_table_cell(&mut self, children: Vec<OmmlNode>) -> Result<(), MathError> {
        let node = merged_single(children)?;
        if let Some(Frame::TableRow(cells)) = self.stack.last_mut() {
            cells.push(node);
            return Ok(());
        }
        Err(structure("mtd outside mtr".into()))
    }

    pub(super) fn characters(&mut self, content: &str) {
        if let Some(Frame::Token(_, text, _)) = self.stack.last_mut() {
            text.push_str(content);
        }
        // Text outside a token element is ignored (matches the Python
        // behaviour, which just prints it).
    }

    pub(super) fn push_child(&mut self, node: OmmlNode) -> Result<(), MathError> {
        match self.stack.last_mut() {
            Some(
                Frame::Math(v)
                | Frame::Row(v)
                | Frame::Frac(v, _)
                | Frame::Sqrt(v)
                | Frame::Root(v)
                | Frame::Sub(v)
                | Frame::Sup(v)
                | Frame::SubSup(v)
                | Frame::Under(v)
                | Frame::Over(v, _)
                | Frame::UnderOver(v)
                | Frame::Fenced(v, _)
                | Frame::Style(v)
                | Frame::Padded(v)
                | Frame::Phantom(v)
                | Frame::Enclose(v)
                | Frame::TableRow(v)
                | Frame::TableData(v)
                | Frame::Action(v, _),
            ) => {
                v.push(node);
            }
            Some(Frame::MultiScripts(children, prescripts)) => {
                if let Some(pre) = prescripts {
                    pre.push(node);
                } else {
                    children.push(node);
                }
            }
            // Direct children of a table should be mtr; others are ignored,
            // as are children of tokens, ignored blocks and empty markers.
            Some(
                Frame::Table(_)
                | Frame::Ignored(_)
                | Frame::Token(..)
                | Frame::None_
                | Frame::PreScripts,
            ) => {}
            None => {
                return Err(structure("no parent frame for child".into()));
            }
        }
        Ok(())
    }

    pub(super) fn result(mut self) -> Result<OmmlNode, MathError> {
        if self.stack.len() != 1 {
            return Err(structure(format!(
                "unclosed elements: {} frames remain on stack",
                self.stack.len()
            )));
        }
        match self.stack.pop() {
            Some(Frame::Math(children)) => Ok(OmmlNode::Math {
                children: merge_mrow_elems(children)?,
            }),
            _ => Err(structure("expected <math> as root".into())),
        }
    }
}
