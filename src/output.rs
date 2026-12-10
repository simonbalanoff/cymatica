use crate::grid::Grid;
use crate::{Error, Result, require};
use std::fmt::Write as FmtWrite;
use std::io::Write;

pub fn read_pgm(input: &str) -> Result<Grid> {
    let tokens: Vec<_> = input
        .lines()
        .flat_map(|line| line.split('#').next().unwrap_or("").split_whitespace())
        .collect();
    require(
        tokens.len() >= 4 && tokens[0] == "P2",
        "Import requires an ASCII P2 PGM image",
    )?;
    let number = |index: usize| -> Result<usize> {
        tokens[index]
            .parse()
            .map_err(|_| Error("Invalid PGM integer".into()))
    };
    let width = number(1)?;
    let height = number(2)?;
    let maximum = number(3)?;
    require(
        (2..=1024).contains(&width) && (2..=1024).contains(&height),
        "PGM dimensions must be in 2..=1024",
    )?;
    require(
        (1..=65535).contains(&maximum) && tokens.len() == 4 + width * height,
        "Invalid PGM range or pixel count",
    )?;
    let mut values = Vec::with_capacity(width * height);
    for index in 4..tokens.len() {
        let value = number(index)?;
        require(value <= maximum, "PGM pixel exceeds maximum")?;
        values.push(value as f64 / maximum as f64);
    }
    Grid::new(width, height, values)?.normalized()
}

pub fn write_pgm(mut writer: impl Write, grid: &Grid) -> std::io::Result<()> {
    let maximum = grid
        .values()
        .iter()
        .copied()
        .fold(0.0, f64::max)
        .max(f64::MIN_POSITIVE);
    writeln!(writer, "P2\n{} {}\n65535", grid.width(), grid.height())?;
    for row in grid.values().chunks(grid.width()) {
        for value in row {
            write!(writer, "{} ", (value / maximum * 65535.0).round() as u16)?;
        }
        writeln!(writer)?;
    }
    Ok(())
}

pub fn comparison_svg(
    target: &Grid,
    predicted: &Grid,
    positions: &[[f64; 2]],
    frequency_hz: f64,
    loss: f64,
) -> String {
    let mut svg = String::from(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1240 575\"><rect width=\"1240\" height=\"575\" fill=\"#101719\"/><g font-family=\"Helvetica,Arial,sans-serif\" fill=\"#eee9d9\">",
    );
    write!(svg, "<text x=\"32\" y=\"45\" font-size=\"24\" letter-spacing=\"5\">CYMATICA</text><text x=\"32\" y=\"74\" font-size=\"13\" fill=\"#a9b5b4\">Draw sound. Hear geometry. / Reference experiment</text><text x=\"32\" y=\"113\" font-size=\"14\">TARGET DENSITY</text><text x=\"436\" y=\"113\" font-size=\"14\">PREDICTED EQUILIBRIUM</text><text x=\"840\" y=\"113\" font-size=\"14\">FINITE-TIME PARTICLES</text>").unwrap();
    for (grid, left) in [(target, 32.0), (predicted, 436.0)] {
        let maximum = grid
            .values()
            .iter()
            .copied()
            .fold(0.0, f64::max)
            .max(f64::MIN_POSITIVE);
        write!(
            svg,
            "<rect x=\"{left}\" y=\"135\" width=\"368\" height=\"368\" fill=\"#080e10\"/>"
        )
        .unwrap();
        let dx = 368.0 / grid.width() as f64;
        let dy = 368.0 / grid.height() as f64;
        for (index, &value) in grid.values().iter().enumerate() {
            let intensity = (value / maximum).sqrt();
            write!(svg, "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"#e4c27e\" opacity=\"{intensity:.4}\"/>", left + (index % grid.width()) as f64 * dx, 135.0 + (index / grid.width()) as f64 * dy, dx + 0.01, dy + 0.01).unwrap();
        }
    }
    svg.push_str("<rect x=\"840\" y=\"135\" width=\"368\" height=\"368\" fill=\"#080e10\"/><g fill=\"#e4c27e\" opacity=\"0.55\">");
    for p in positions {
        write!(
            svg,
            "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"0.65\"/>",
            840.0 + p[0] * 368.0,
            135.0 + p[1] * 368.0
        )
        .unwrap();
    }
    write!(svg, "</g><text x=\"32\" y=\"535\" font-size=\"14\">{frequency_hz:.3} Hz / squared Hellinger loss {loss:.6} / lower is better</text><text x=\"32\" y=\"558\" font-size=\"12\" fill=\"#a9b5b4\">Simply supported thin plate / uncalibrated independent-grain diffusion / panels use normalized coordinates</text></g></svg>").unwrap();
    svg
}
