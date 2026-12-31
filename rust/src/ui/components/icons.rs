//! Ícones do Lucide (ISC), os mesmos da crate `icons` do RustUI. Só os usados: a crate puxaria o Dioxus com todos os recursos.
#![allow(non_snake_case)]
use dioxus::prelude::*;

macro_rules! icons {
    ($($name:ident: $($d:literal)+;)*) => { $(
        #[component]
        pub fn $name(#[props(into, default)] class: String) -> Element {
            rsx! {
                svg {
                    class: "{class}",
                    "aria-hidden": "true",
                    width: "24", height: "24",
                    view_box: "0 0 24 24",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "2",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    $(path { d: $d })+
                }
            }
        }
    )* };
}

icons! {
    ArrowLeft: "m12 19-7-7 7-7" "M19 12H5";
    ArrowUpDown: "m21 16-4 4-4-4" "M17 20V4" "m3 8 4-4 4 4" "M7 4v16";
    Check: "M20 6 9 17l-5-5";
    ChevronDown: "m6 9 6 6 6-6";
    ChevronFirst: "m17 18-6-6 6-6" "M7 6v12";
    ChevronLast: "m7 18 6-6-6-6" "M17 6v12";
    ChevronLeft: "m15 18-6-6 6-6";
    ChevronRight: "m9 18 6-6-6-6";
    ChevronUp: "m18 15-6-6-6 6";
    ExternalLink: "M15 3h6v6" "M10 14 21 3" "M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6";
    House: "M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-7H9v7H4a1 1 0 0 1-1-1z";
    List: "M4 6h16" "M4 12h16" "M4 18h10";
    Minus: "M5 12h14";
    Plus: "M5 12h14" "M12 5v14";
    RotateCw: "M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8" "M21 3v5h-5";
    Sliders: "M4 7h10" "M18 7h2" "M4 17h2" "M10 17h10" "M14 7a2 2 0 1 0 4 0 2 2 0 0 0-4 0" "M6 17a2 2 0 1 0 4 0 2 2 0 0 0-4 0";
    Target: "M12 2v4" "M12 18v4" "M2 12h4" "M18 12h4" "M6 12a6 6 0 1 0 12 0 6 6 0 0 0-12 0" "M11 12a1 1 0 1 0 2 0 1 1 0 0 0-2 0";
    User: "M8 8a4 4 0 1 0 8 0 4 4 0 0 0-8 0" "M4 21c0-4.500 3.500-7 8-7s8 2.500 8 7";
    X: "M18 6 6 18" "m6 6 12 12";
}
