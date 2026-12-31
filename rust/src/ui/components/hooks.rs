use dioxus::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(1);

pub fn use_random_id_for(element: &str) -> String {
    use_hook(|| format!("{element}_rust_ui_{}", COUNTER.fetch_add(1, Ordering::Relaxed)))
}

/// Returns (`on_scroll_handler`, `can_scroll_up`, `can_scroll_down`).
/// Attach `on_scroll` to the scrollable element's onscroll event.
pub fn use_can_scroll_vertical() -> (impl Fn(Event<ScrollData>) + Clone, ReadSignal<bool>, ReadSignal<bool>) {
    let can_up = use_signal(|| false);
    let can_down = use_signal(|| false);
    let on_scroll = move |ev: Event<ScrollData>| {
        let (mut can_up, mut can_down) = (can_up, can_down);
        let scroll_top = ev.scroll_top();
        can_up.set(scroll_top > 0.0);
        can_down.set(scroll_top < f64::from(ev.scroll_height()) - f64::from(ev.client_height()) - 1.0);
    };
    (on_scroll, can_up.into(), can_down.into())
}
