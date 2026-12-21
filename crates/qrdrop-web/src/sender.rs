use std::collections::VecDeque;

use super::*;
use wasm_bindgen::closure::Closure;

pub(super) struct BatchSender {
    join: String,
    device_ticket: String,
    controls: Rc<Controls>,
    input: HtmlInputElement,
    folder: HtmlInputElement,
    status: Element,
    selection_info: Element,
    queue_info: Element,
    send_button: HtmlButtonElement,
    enqueue: HtmlButtonElement,
    draft: RefCell<Vec<File>>,
    waiting: RefCell<VecDeque<Vec<File>>>,
    retry: RefCell<Option<Vec<File>>>,
    running: Cell<bool>,
}

impl BatchSender {
    pub(super) fn bind(
        document: &web_sys::Document,
        input: HtmlInputElement,
        folder: HtmlInputElement,
        status: Element,
        send_button: HtmlButtonElement,
        join: String,
        device_ticket: String,
        controls: Rc<Controls>,
    ) -> std::result::Result<(), JsValue> {
        let element = |id| {
            document
                .get_element_by_id(id)
                .ok_or_else(|| JsValue::from_str("missing queue control"))
        };
        let sender = Rc::new(Self {
            join,
            device_ticket,
            controls,
            input,
            folder,
            status,
            send_button,
            selection_info: element("selection-info")?,
            queue_info: element("queue-info")?,
            enqueue: element("enqueue")?.dyn_into()?,
            draft: RefCell::default(),
            waiting: RefCell::default(),
            retry: RefCell::default(),
            running: Cell::new(false),
        });
        for (picker, other) in [
            (&sender.input, &sender.folder),
            (&sender.folder, &sender.input),
        ] {
            let input = picker.clone();
            let other = other.clone();
            let sender = sender.clone();
            listen(picker, "change", move || {
                let Some(selected) = input.files() else {
                    return;
                };
                if selected.length() == 0 {
                    return;
                }
                let files = (0..selected.length())
                    .filter_map(|i| selected.get(i))
                    .collect();
                sender.draft.replace(files);
                other.set_value("");
                sender.refresh();
            })?;
        }
        let queue = sender.clone();
        listen(&sender.enqueue, "click", move || {
            let files = queue.take_draft();
            if !files.is_empty() {
                queue.waiting.borrow_mut().push_back(files);
                queue.refresh();
            }
        })?;
        let queue = sender.clone();
        listen(&sender.send_button, "click", move || queue.start())?;
        sender.refresh();
        Ok(())
    }

    fn take_draft(&self) -> Vec<File> {
        self.input.set_value("");
        self.folder.set_value("");
        self.draft.take()
    }

    fn refresh(&self) {
        let selected = self.draft.borrow().len();
        let waiting = self.waiting.borrow();
        let retry = self.retry.borrow();
        let running = self.running.get();
        let next = !waiting.is_empty() && self.controls.state.resume.borrow().is_none();
        self.selection_info.set_text_content(
            (selected != 0)
                .then(|| format!("Đã chọn {selected} tệp."))
                .as_deref(),
        );
        let mut messages = Vec::new();
        if let Some(files) = retry.as_ref() {
            messages.push(format!("Lượt cần gửi tiếp có {} tệp.", files.len()));
        }
        if !waiting.is_empty() {
            let files: usize = waiting.iter().map(Vec::len).sum();
            messages.push(format!(
                "Đang chờ: {} lượt gửi, {files} tệp.",
                waiting.len()
            ));
        }
        self.queue_info.set_text_content(Some(&messages.join(" ")));
        self.enqueue
            .set_hidden(!running && retry.is_none() && !next);
        self.enqueue.set_disabled(selected == 0);
        self.send_button.set_hidden(running);
        self.send_button
            .set_disabled(running || (retry.is_none() && !next && selected == 0));
        self.send_button.set_text_content(Some(if retry.is_some() {
            "Gửi tiếp"
        } else if next {
            "Gửi lượt kế tiếp"
        } else {
            "Gửi tệp"
        }));
    }

    fn start(self: &Rc<Self>) {
        if self.running.get() {
            return;
        }
        let files = if let Some(files) = self.retry.take() {
            files
        } else if !self.waiting.borrow().is_empty() && self.controls.state.resume.borrow().is_none()
        {
            self.waiting.borrow_mut().pop_front().unwrap_or_default()
        } else {
            self.take_draft()
        };
        if files.is_empty() {
            return;
        }
        self.running.set(true);
        self.refresh();
        let sender = self.clone();
        spawn_local(async move { sender.run(files).await });
    }

    async fn run(&self, mut files: Vec<File>) {
        loop {
            self.controls.begin();
            self.status
                .set_text_content(Some("Đang gửi yêu cầu đến máy tính…"));
            let result = send(
                &files,
                &self.join,
                &self.device_ticket,
                &self.status,
                &self.controls.state,
            )
            .await;
            let ticket = self.controls.state.ticket.take();
            if self.controls.state.cancelled.get() {
                let message = self.cancel_batch(ticket.as_deref()).await;
                self.status.set_text_content(Some(message));
                break;
            }
            match result {
                Ok(()) => {
                    clear_resume(&self.join, &self.controls.state);
                    let next = self.waiting.borrow_mut().pop_front();
                    if let Some(next) = next {
                        files = next;
                        self.refresh();
                        continue;
                    }
                    self.status.set_text_content(Some(
                        "Đã lưu tất cả tệp trên máy tính. Bạn có thể gửi thêm.",
                    ));
                }
                Err(error) => {
                    self.status.set_text_content(Some(&error));
                    if matches!(error, SendError::Retry(_)) {
                        self.retry.replace(Some(files));
                    }
                }
            }
            break;
        }
        progress(None);
        self.controls.end();
        self.running.set(false);
        self.refresh();
    }

    async fn cancel_batch(&self, ticket: Option<&str>) -> &'static str {
        if let Some(ticket) = ticket {
            let request = Request::post("/api/cancel").header("Authorization", &format!("Bearer {ticket}"));
            let confirmed = upload_io::request(request, None)
                .await
                .is_ok_and(|r| matches!(r.status(), 204 | 410));
            if !confirmed {
                return "Chưa xác nhận được lượt hủy. Hãy tắt nhận tệp trên máy tính.";
            }
            clear_resume(&self.join, &self.controls.state);
        }
        "Đã hủy lượt gửi. Bạn có thể chọn tệp khác."
    }
}

fn listen(
    target: &web_sys::EventTarget,
    event: &str,
    callback: impl FnMut() + 'static,
) -> std::result::Result<(), JsValue> {
    let closure = Closure::<dyn FnMut()>::new(callback);
    target.add_event_listener_with_callback(event, closure.as_ref().unchecked_ref())?;
    closure.forget();
    Ok(())
}
