use dioxus::prelude::*;
use shakmaty::{Chess, Color, File, Move, Position, Rank, Role, Square};

use super::ClassIcon;
use crate::analysis::Class;

pub const GREEN: &str = "#4f9a2f";
pub const RED: &str = "#ca3431";

#[derive(Clone, PartialEq)]
pub struct Arrow {
    pub from: Square,
    pub to: Square,
    pub color: &'static str,
}

impl Arrow {
    /// `None` se o UCI não for de um lance comum
    pub fn from_uci(uci: &str, color: &'static str) -> Option<Self> {
        Some(Self { from: uci.get(..2)?.parse().ok()?, to: uci.get(2..4)?.parse().ok()?, color })
    }
}

/// Coluna e linha na tela, de 0 a 7, a partir do canto superior esquerdo
fn xy(sq: Square, flipped: bool) -> (u32, u32) {
    let (f, r) = (u32::from(sq.file()), u32::from(sq.rank()));
    if flipped { (7 - f, r) } else { (f, 7 - r) }
}

/// Tabuleiro. Com `onmove`, aceita cliques, e só destinos legais.
#[component]
pub fn Board(
    pos: Chess,
    #[props(default)] flipped: bool,
    #[props(default)] last: Option<(Square, Square)>,
    #[props(default)] arrows: Vec<Arrow>,
    #[props(default)] badge: Option<(Square, Class)>,
    onmove: Option<EventHandler<Move>>,
) -> Element {
    let mut selected = use_signal(|| None::<Square>);
    let moves: Vec<Move> = match (onmove, selected()) {
        (Some(_), Some(from)) => pos.legal_moves().into_iter().filter(|m| m.from() == Some(from)).collect(),
        _ => vec![],
    };
    let mut squares: Vec<Square> = Rank::ALL.into_iter().rev().flat_map(|r| File::ALL.map(|f| Square::from_coords(f, r))).collect();
    if flipped {
        squares.reverse();
    }
    rsx! {
        div { class: "board",
            div { class: "squares",
                for sq in squares {
                    {
                        // shortcut: promoção sempre em dama, a escolha da peça entra na fase 5
                        let target = moves.iter().find(|m| target_of(m) == sq && matches!(m.promotion(), None | Some(Role::Queen))).copied();
                        let piece = pos.board().piece_at(sq);
                        let mine = piece.is_some_and(|p| p.color == pos.turn());
                        let (x, y) = xy(sq, flipped);
                        let mut class = String::from(if sq.is_light() { "sq light" } else { "sq" });
                        if last.is_some_and(|(a, b)| a == sq || b == sq) { class += " hl" }
                        if selected() == Some(sq) { class += " sel" }
                        rsx! {
                            button {
                                key: "{sq}",
                                r#type: "button",
                                class,
                                "aria-label": "{sq}",
                                disabled: onmove.is_none(),
                                onclick: move |_| {
                                    if let (Some(m), Some(onmove)) = (target, onmove) {
                                        selected.set(None);
                                        onmove.call(m);
                                    } else {
                                        selected.set((mine && selected() != Some(sq)).then_some(sq));
                                    }
                                },
                                if x == 0 { span { class: "coord rank", {sq.rank().char().to_string()} } }
                                if y == 7 { span { class: "coord file", {sq.file().char().to_string()} } }
                                if let Some(p) = piece {
                                    img { src: piece_src(p.color, p.role), alt: "", draggable: false }
                                }
                                if target.is_some() { span { class: if piece.is_some() { "hint capture" } else { "hint" } } }
                            }
                        }
                    }
                }
            }
            svg { class: "overlay", view_box: "0 0 8 8",
                for a in arrows { ArrowShape { key: "{a.from}{a.to}", arrow: a, flipped } }
            }
            if let Some((sq, cls)) = badge {
                {
                    let (x, y) = xy(sq, flipped);
                    rsx! {
                        div { class: "badge", style: "left:calc({f64::from(x + 1) * 12.5}% - 14px);top:calc({f64::from(y) * 12.5}% - 10px)",
                            ClassIcon { cls, size: "size-[26px] text-xs border-2 border-white" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ArrowShape(arrow: Arrow, flipped: bool) -> Element {
    let center = |sq| {
        let (x, y) = xy(sq, flipped);
        (f64::from(x) + 0.5, f64::from(y) + 0.5)
    };
    let ((x1, y1), (x2, y2)) = (center(arrow.from), center(arrow.to));
    let len = (x2 - x1).hypot(y2 - y1);
    let (ux, uy) = ((x2 - x1) / len, (y2 - y1) / len);
    let (ex, ey) = (x2 - ux * 0.42, y2 - uy * 0.42); // base da ponta
    let (px, py) = (-uy * 0.24, ux * 0.24);
    rsx! {
        g { opacity: "0.82",
            line { x1: x1 + ux * 0.2, y1: y1 + uy * 0.2, x2: ex, y2: ey, stroke: arrow.color, stroke_width: "0.16", stroke_linecap: "round" }
            polygon { points: "{x2},{y2} {ex + px},{ey + py} {ex - px},{ey - py}", fill: arrow.color }
        }
    }
}

pub fn piece_src(color: Color, role: Role) -> String {
    format!("/pieces/{}{}.svg", color.char(), role.upper_char())
}

/// Casa de destino do rei no roque (a shakmaty usa a casa da torre).
fn target_of(m: &Move) -> Square {
    m.castling_side().map_or(m.to(), |side| Square::from_coords(side.king_to_file(), m.to().rank()))
}
