use dioxus::{html::input_data::MouseButton, prelude::*};
use shakmaty::{Board as Pieces, Chess, Color, File, Move, Position, Rank, Role, Square};
use std::{cell::RefCell, rc::Rc};

use super::ClassIcon;
use crate::analysis::Class;

pub const GREEN: &str = "#4f9a2f";
pub const RED: &str = "#ca3431";

/// Uma seta ou, se as duas casas são a mesma, um círculo
#[derive(Clone, Copy, PartialEq)]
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

/// Desenha a marca, ou apaga a que já está ali. `None` limpa todas.
pub fn toggle_mark(marks: &mut Vec<Arrow>, mark: Option<Arrow>) {
    let Some(mark) = mark else { return marks.clear() };
    let repeated = marks.contains(&mark);
    marks.retain(|m| (m.from, m.to) != (mark.from, mark.to));
    if !repeated {
        marks.push(mark);
    }
}

/// Coluna e linha na tela, de 0 a 7, a partir do canto superior esquerdo
fn xy(sq: Square, flipped: bool) -> (u32, u32) {
    let (f, r) = (u32::from(sq.file()), u32::from(sq.rank()));
    if flipped { (7 - f, r) } else { (f, 7 - r) }
}

/// Peças que mudaram de casa entre duas posições, como (de, para)
fn moved(prev: &Pieces, next: &Pieces) -> Vec<(Square, Square)> {
    let changed: Vec<Square> = Square::ALL.into_iter().filter(|s| prev.piece_at(*s) != next.piece_at(*s)).collect();
    let mut moves: Vec<(Square, Square)> = vec![];
    for &to in &changed {
        let Some(piece) = next.piece_at(to) else { continue };
        let from = changed.iter().copied().filter(|f| prev.piece_at(*f) == Some(piece) && moves.iter().all(|m| m.0 != *f));
        moves.extend(from.min_by_key(|f| f.distance(to)).map(|from| (from, to)));
    }
    moves
}

/// A última posição desenhada e as peças que deslizam até a atual
#[derive(Default)]
struct Slide {
    pos: Option<Pieces>,
    moves: Vec<(Square, Square)>,
    /// Alterna entre dois nomes de animação: repetir o mesmo nome não a reinicia
    odd: bool,
}

/// Cor da marca pela tecla segurada
fn mark_color(held: Modifiers) -> &'static str {
    if held.shift() {
        "#e04848"
    } else if held.ctrl() {
        "#3b8fd9"
    } else if held.alt() {
        "#4fae3c"
    } else {
        "#f0a030"
    }
}

const PROMOTIONS: [(Role, &str); 4] = [(Role::Queen, "Dama"), (Role::Knight, "Cavalo"), (Role::Rook, "Torre"), (Role::Bishop, "Bispo")];

/// Tabuleiro. Com `onmove`, aceita cliques e arraste (ver `KEYS` em mod.rs), e só destinos legais.
/// Com `onmark`, o botão direito desenha; `None` pede para limpar.
#[component]
pub fn Board(
    pos: Chess,
    #[props(default)] flipped: bool,
    #[props(default)] last: Option<(Square, Square)>,
    #[props(default)] arrows: Vec<Arrow>,
    #[props(default)] badge: Option<(Square, Class)>,
    #[props(default)] animation: u32,
    #[props(default)] marks: Vec<Arrow>,
    /// Casa destacada como dica
    #[props(default)]
    hint: Option<Square>,
    onmove: Option<EventHandler<Move>>,
    onmark: Option<EventHandler<Option<Arrow>>>,
) -> Element {
    let mut selected = use_signal(|| None::<Square>);
    let mut promoting = use_signal(|| None::<Square>);
    let mut drawing = use_signal(|| None::<Arrow>);
    // a escolha feita numa posição não vale na outra
    use_effect(use_reactive!(|pos| {
        let _ = pos;
        selected.set(None);
        promoting.set(None);
    }));
    let moves: Vec<Move> = match (onmove, selected()) {
        (Some(_), Some(from)) => pos.legal_moves().into_iter().filter(|m| m.from() == Some(from)).collect(),
        _ => vec![],
    };
    let slide = use_hook(|| Rc::new(RefCell::new(Slide::default())));
    let mut slide = slide.borrow_mut();
    if slide.pos.as_ref() != Some(pos.board()) {
        let moves = slide.pos.as_ref().map_or(vec![], |prev| moved(prev, pos.board()));
        // saltos grandes de posição não animam
        slide.moves = if animation > 0 && moves.len() <= 3 { moves } else { vec![] };
        slide.odd = !slide.odd;
        slide.pos = Some(pos.board().clone());
    }
    let mut squares: Vec<Square> = Rank::ALL.into_iter().rev().flat_map(|r| File::ALL.map(|f| Square::from_coords(f, r))).collect();
    if flipped {
        squares.reverse();
    }
    rsx! {
        div { class: "board",
            div { class: "squares",
                for sq in squares {
                    {
                        let target = moves.iter().find(|m| target_of(m) == sq).copied();
                        let piece = pos.board().piece_at(sq);
                        let mine = onmove.is_some() && piece.is_some_and(|p| p.color == pos.turn());
                        let (x, y) = xy(sq, flipped);
                        let mut class = String::from(if sq.is_light() { "sq light" } else { "sq" });
                        if last.is_some_and(|(a, b)| a == sq || b == sq) { class += " hl" }
                        if hint == Some(sq) { class += " tip" }
                        if selected() == Some(sq) { class += " sel" }
                        let slide_from = slide.moves.iter().find(|m| m.1 == sq).map(|m| {
                            let (fx, fy) = xy(m.0, flipped);
                            let offset = |a: u32, b: u32| (i64::from(a) - i64::from(b)) * 100;
                            let name = if slide.odd { "slide-a" } else { "slide-b" };
                            format!("--dx:{}%;--dy:{}%;animation:{name} {animation}ms cubic-bezier(.35,0,.25,1)", offset(fx, x), offset(fy, y))
                        });
                        if slide_from.is_some() { class += " moving" }
                        rsx! {
                            button {
                                key: "{sq}",
                                r#type: "button",
                                class,
                                "aria-label": "{sq}",
                                "data-mine": mine,
                                disabled: onmove.is_none() && onmark.is_none(),
                                onpointerdown: move |e| {
                                    let color = mark_color(e.modifiers());
                                    drawing.set((onmark.is_some() && e.trigger_button() == Some(MouseButton::Secondary)).then_some(Arrow { from: sq, to: sq, color }));
                                },
                                onpointerenter: move |e| {
                                    if let Some(d) = drawing() {
                                        // soltou fora do tabuleiro
                                        drawing.set(e.held_buttons().contains(MouseButton::Secondary).then_some(Arrow { to: sq, ..d }));
                                    }
                                },
                                onpointerup: move |_| {
                                    if let (Some(d), Some(onmark)) = (drawing.take(), onmark) {
                                        onmark.call(Some(d));
                                    }
                                },
                                onclick: move |_| {
                                    if let Some(onmark) = onmark {
                                        onmark.call(None);
                                    }
                                    if target.is_some_and(|m| m.is_promotion()) {
                                        promoting.set(Some(sq));
                                    } else if let (Some(m), Some(onmove)) = (target, onmove) {
                                        selected.set(None);
                                        onmove.call(m);
                                    } else {
                                        selected.set((mine && selected() != Some(sq)).then_some(sq));
                                    }
                                },
                                if x == 0 { span { class: "coord rank", {sq.rank().char().to_string()} } }
                                if y == 7 { span { class: "coord file", {sq.file().char().to_string()} } }
                                if let Some(p) = piece {
                                    img { src: piece_src(p.color, p.role), alt: "", decoding: "sync", draggable: false, style: slide_from }
                                }
                                if target.is_some() { span { class: if piece.is_some() { "hint capture" } else { "hint" } } }
                            }
                        }
                    }
                }
            }
            svg { class: "overlay", view_box: "0 0 8 8",
                for (i, a) in arrows.into_iter().chain(marks).chain(drawing()).enumerate() { ArrowShape { key: "{i}", arrow: a, flipped } }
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
            if let Some(to) = promoting() {
                div { class: "absolute inset-0 z-3 rounded bg-black/45", onclick: move |_| { promoting.set(None); selected.set(None) },
                    for (i, (role, name)) in PROMOTIONS.into_iter().enumerate() {
                        if let Some(m) = moves.iter().find(|m| m.to() == to && m.promotion() == Some(role)).copied() {
                            {
                                // da casa de chegada para dentro do tabuleiro
                                let (x, y) = xy(to, flipped);
                                let y = if y == 0 { i as u32 } else { y - i as u32 };
                                rsx! {
                                    button {
                                        key: "{name}",
                                        r#type: "button",
                                        class: "absolute size-[12.5%] cursor-pointer rounded-full bg-[#f2f2f2] p-1 shadow-md transition-colors hover:bg-primary",
                                        style: "left:{f64::from(x) * 12.5}%;top:{f64::from(y) * 12.5}%",
                                        "aria-label": "Promover a {name}",
                                        onclick: move |e| {
                                            e.stop_propagation();
                                            promoting.set(None);
                                            selected.set(None);
                                            if let Some(onmove) = onmove {
                                                onmove.call(m);
                                            }
                                        },
                                        img { class: "size-full", src: piece_src(pos.turn(), role), alt: "" }
                                    }
                                }
                            }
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
    if arrow.from == arrow.to {
        return rsx! { circle { cx: x1, cy: y1, r: "0.44", fill: "none", stroke: arrow.color, stroke_width: "0.08", opacity: "0.85" } };
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use shakmaty::uci::UciMove;

    #[test]
    fn pecas_que_deslizam() {
        let mut pos = Chess::default();
        for uci in ["e2e4", "e7e5", "g1f3", "b8c6", "f1c4", "g8f6"] {
            let m = uci.parse::<UciMove>().unwrap().to_move(&pos).unwrap();
            pos.play_unchecked(m);
        }
        let before = pos.board().clone();
        let castle = "e1g1".parse::<UciMove>().unwrap().to_move(&pos).unwrap();
        pos.play_unchecked(castle);
        assert_eq!(moved(&before, pos.board()), [(Square::H1, Square::F1), (Square::E1, Square::G1)]);
        assert_eq!(moved(pos.board(), &before).len(), 2);
        assert!(moved(&before, &before).is_empty());
    }
}
