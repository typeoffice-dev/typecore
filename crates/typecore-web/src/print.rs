//! The browser's print window over a document the app made ready to print
//! (`App::take_print_request`).
//!
//! The document is loaded into a frame the page shows nothing of, in the browser's own PDF
//! view, and the frame is printed, so the print window has the document's pages and paper. A
//! browser that shows no PDF inside a page, or refuses to print one there, is given the document
//! as a download, which the person prints from the app that opens it.

use std::cell::RefCell;
use std::mem;
use std::rc::Rc;

use js_sys::Reflect;
use typecore_apphost::print::{PrintDocument, Printed};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::{Closure, JsValue};

use crate::page::{Inbox, object_url, save_as};

/// The media type of the document.
const PDF_MIME: &str = "application/pdf";

/// How the page keeps the frame out of sight and out of the way: a browser loads no document
/// into a frame that is not laid out.
const UNSEEN: &str = "position: fixed; right: 0; bottom: 0; width: 1px; height: 1px; \
                      border: 0; opacity: 0; pointer-events: none";

/// A document given to the browser to print. It is held until the next one: the browser reads
/// the frame and the address for as long as its print window is open.
pub struct Printout {
    /// The address the document stands at.
    url: String,
    /// The frame it is loaded into, and what runs once it is; none where it was saved.
    frame: Option<(web_sys::HtmlIFrameElement, Closure<dyn FnMut()>)>,
}

impl Drop for Printout {
    fn drop(&mut self) {
        if let Some((frame, _)) = &self.frame {
            frame.set_onload(None);
            frame.remove();
        }
        if let Err(error) = web_sys::Url::revoke_object_url(&self.url) {
            web_sys::console::error_1(&error);
        }
    }
}

/// Asks the browser to print `document` and lets the one printed before go. What became of it
/// comes into `inbox` ([`Inbox::printed`]) once the person closed the print window.
pub fn print(document: &PrintDocument, inbox: &Rc<RefCell<Inbox>>, held: &mut Option<Printout>) {
    *held = None;
    match given(document, inbox) {
        Ok(printout) => *held = Some(printout),
        Err(error) => {
            web_sys::console::error_1(&error);
            answer(inbox, Printed::Failed);
        }
    }
}

/// Loads `document` into a frame that is printed once it holds it, or saves it where the
/// browser shows no PDF inside a page.
fn given(document: &PrintDocument, inbox: &Rc<RefCell<Inbox>>) -> Result<Printout, JsValue> {
    let mut printout = Printout {
        url: object_url(&document.pdf, PDF_MIME)?,
        frame: None,
    };
    if !shows_pdfs() {
        save_as(&printout.url, &document.file_name)?;
        answer(inbox, Printed::Saved);
        return Ok(printout);
    }
    let page = web_sys::window()
        .and_then(|w| w.document())
        .ok_or_else(|| JsValue::from_str("no document"))?;
    let body = page.body().ok_or_else(|| JsValue::from_str("no body"))?;
    let frame = page
        .create_element("iframe")?
        .dyn_into::<web_sys::HtmlIFrameElement>()?;
    frame.set_attribute("aria-hidden", "true")?;
    frame.set_attribute("tabindex", "-1")?;
    frame.set_attribute("style", UNSEEN)?;

    let mut asked = false;
    let loaded = Closure::<dyn FnMut()>::new({
        let (frame, url) = (frame.clone(), printout.url.clone());
        let (name, inbox) = (document.file_name.clone(), Rc::clone(inbox));
        move || {
            // The browser's own PDF view may load what it draws with into the same frame.
            if !mem::replace(&mut asked, true) {
                answer(&inbox, printed(&frame, &url, &name));
            }
        }
    });
    frame.set_onload(Some(loaded.as_ref().unchecked_ref()));
    frame.set_src(&printout.url);
    body.append_child(&frame)?;
    printout.frame = Some((frame, loaded));
    Ok(printout)
}

/// Prints the document `frame` holds, which returns once the print window closed; saves what
/// stands at `url` as `name` where the browser refuses.
fn printed(frame: &web_sys::HtmlIFrameElement, url: &str, name: &str) -> Printed {
    let asked = frame
        .content_window()
        .ok_or_else(|| JsValue::from_str("the frame has no window"))
        .and_then(|window| window.print());
    let Err(refused) = asked else {
        return Printed::Shown;
    };
    web_sys::console::warn_1(&refused);
    match save_as(url, name) {
        Ok(()) => Printed::Saved,
        Err(error) => {
            web_sys::console::error_1(&error);
            Printed::Failed
        }
    }
}

/// Whether the browser shows a PDF inside a page, as it says itself; one that does not say so
/// is asked to and saves the document when it refuses.
fn shows_pdfs() -> bool {
    web_sys::window()
        .and_then(|w| Reflect::get(&w.navigator(), &"pdfViewerEnabled".into()).ok())
        .and_then(|told| told.as_bool())
        .unwrap_or(true)
}

/// Hands the app what became of the document, and asks for the frame that takes it.
fn answer(inbox: &Rc<RefCell<Inbox>>, printed: Printed) {
    let mut inbox = inbox.borrow_mut();
    inbox.printed = Some(printed);
    if let Some(ctx) = &inbox.repaint {
        ctx.request_repaint();
    }
}
