// Silences "never used" warnings while helpers wait for movegen/search. Remove later.
#![allow(dead_code)]

mod board;
mod moves;

use board::Position;

fn main() {
    // Day 1: parse a FEN (from the command line, or the start position) and print it.
    // Example: cargo run --release -- "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1"
    // Later this becomes the UCI loop.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pos = if args.is_empty() {
        Position::startpos()
    } else {
        match Position::from_fen(&args.join(" ")) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
    };
    println!("{pos}");
}
