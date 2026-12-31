use dioxus::prelude::*;
use shakmaty::{Chess, File, Move, Position, Rank, Square};

/// Tabuleiro clicável. Só destinos legais são aceitos.
#[component]
pub fn Board(pos: Chess, last: Option<(Square, Square)>, onmove: EventHandler<Move>) -> Element {
    let mut selected = use_signal(|| None::<Square>);
    let moves: Vec<Move> = pos.legal_moves().into_iter().filter(|m| Some(m.from().unwrap_or(m.to())) == selected()).collect();
    rsx! {
        div { class: "board",
            for sq in Rank::ALL.into_iter().rev().flat_map(|r| File::ALL.map(|f| Square::from_coords(f, r))) {
                {
                    let target = moves.iter().find(|m| target_of(m) == sq).cloned();
                    let piece = pos.board().piece_at(sq);
                    let mine = piece.is_some_and(|p| p.color == pos.turn());
                    let mut class = String::from("sq");
                    if sq.is_light() { class += " light" }
                    if last.is_some_and(|(a, b)| a == sq || b == sq) { class += " hl" }
                    if selected() == Some(sq) { class += " sel" }
                    rsx! {
                        button {
                            key: "{sq}",
                            r#type: "button",
                            class,
                            "aria-label": "{sq}",
                            onclick: move |_| {
                                if let Some(m) = target {
                                    selected.set(None);
                                    onmove.call(m);
                                } else {
                                    selected.set((mine && selected() != Some(sq)).then_some(sq));
                                }
                            },
                            if let Some(p) = piece {
                                img { src: "/pieces/{p.color.fold_wb('w', 'b')}{p.role.upper_char()}.svg", alt: "", draggable: false }
                            }
                            if moves.iter().any(|m| target_of(m) == sq) {
                                span { class: if piece.is_some() { "hint capture" } else { "hint" } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Casa de destino do rei no roque (shakmaty usa a casa da torre).
fn target_of(m: &Move) -> Square {
    m.castling_side().map_or(m.to(), |side| Square::from_coords(side.king_to_file(), m.to().rank()))
}
