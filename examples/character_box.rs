use std::sync::Arc;

use pretext_rs::{
    HeuristicTextMeasurer, TextMeasurer, layout_with_lines, prepare_with_segments,
    set_text_measurer,
};

#[derive(Debug)]
struct CharacterCellMeasurer;

impl TextMeasurer for CharacterCellMeasurer {
    fn measure_text(&self, text: &str, _font: &str) -> f64 {
        text.chars().count() as f64
    }
}

#[derive(Clone, Copy, Debug)]
enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug)]
enum StyleKind {
    Single,
    Double,
    Ascii,
    Rounded,
    Heavy,
}

#[derive(Clone, Copy, Debug)]
struct BorderStyle {
    top_left: char,
    top_right: char,
    bottom_left: char,
    bottom_right: char,
    horizontal: char,
    vertical: char,
}

#[derive(Debug)]
struct Config {
    width: usize,
    text: String,
    title: Option<String>,
    style: StyleKind,
    align: Align,
}

fn parse_align(value: &str) -> Align {
    match value {
        "left" => Align::Left,
        "center" => Align::Center,
        "right" => Align::Right,
        other => panic!("unsupported --align value: {other}"),
    }
}

fn parse_style(value: &str) -> StyleKind {
    match value {
        "single" => StyleKind::Single,
        "double" => StyleKind::Double,
        "ascii" => StyleKind::Ascii,
        "rounded" => StyleKind::Rounded,
        "heavy" => StyleKind::Heavy,
        other => panic!("unsupported --style value: {other}"),
    }
}

fn border_style(kind: StyleKind) -> BorderStyle {
    match kind {
        StyleKind::Single => BorderStyle {
            top_left: '┌',
            top_right: '┐',
            bottom_left: '└',
            bottom_right: '┘',
            horizontal: '─',
            vertical: '│',
        },
        StyleKind::Double => BorderStyle {
            top_left: '╔',
            top_right: '╗',
            bottom_left: '╚',
            bottom_right: '╝',
            horizontal: '═',
            vertical: '║',
        },
        StyleKind::Ascii => BorderStyle {
            top_left: '+',
            top_right: '+',
            bottom_left: '+',
            bottom_right: '+',
            horizontal: '-',
            vertical: '|',
        },
        StyleKind::Rounded => BorderStyle {
            top_left: '╭',
            top_right: '╮',
            bottom_left: '╰',
            bottom_right: '╯',
            horizontal: '─',
            vertical: '│',
        },
        StyleKind::Heavy => BorderStyle {
            top_left: '┏',
            top_right: '┓',
            bottom_left: '┗',
            bottom_right: '┛',
            horizontal: '━',
            vertical: '┃',
        },
    }
}

fn parse_config() -> Config {
    let mut width = 24usize;
    let mut text = None;
    let mut title = Some("Demo".to_string());
    let mut style = StyleKind::Single;
    let mut align = Align::Left;
    let mut positional = Vec::new();

    for arg in std::env::args().skip(1) {
        if let Some(value) = arg.strip_prefix("--width=") {
            width = value.parse::<usize>().expect("valid --width");
        } else if let Some(value) = arg.strip_prefix("--text=") {
            text = Some(value.to_string());
        } else if let Some(value) = arg.strip_prefix("--title=") {
            title = if value.is_empty() {
                None
            } else {
                Some(value.to_string())
            };
        } else if let Some(value) = arg.strip_prefix("--style=") {
            style = parse_style(value);
        } else if let Some(value) = arg.strip_prefix("--align=") {
            align = parse_align(value);
        } else {
            positional.push(arg);
        }
    }

    let text = text.unwrap_or_else(|| {
        if positional.is_empty() {
            "pretext-rs lays out text and then renders it inside a character box.".to_string()
        } else {
            positional.join(" ")
        }
    });

    Config {
        width,
        text,
        title,
        style,
        align,
    }
}

fn pad_to_width(text: &str, width: usize, align: Align) -> String {
    let current = text.chars().count();
    if current >= width {
        return text.to_string();
    }

    let padding = width - current;
    match align {
        Align::Left => format!("{text}{}", " ".repeat(padding)),
        Align::Center => {
            let left = padding / 2;
            let right = padding - left;
            format!("{}{}{}", " ".repeat(left), text, " ".repeat(right))
        }
        Align::Right => format!("{}{}", " ".repeat(padding), text),
    }
}

fn render_top_border(style: BorderStyle, width: usize, title: Option<&str>) -> String {
    if let Some(title) = title {
        let title_segment = format!(" {title} ");
        let title_width = title_segment.chars().count();
        let usable_width = width.max(title_width);
        let remaining = usable_width - title_width;
        let left = remaining / 2;
        let right = remaining - left;
        return format!(
            "{}{}{}{}{}",
            style.top_left,
            style.horizontal.to_string().repeat(left),
            title_segment,
            style.horizontal.to_string().repeat(right),
            style.top_right
        );
    }

    format!(
        "{}{}{}",
        style.top_left,
        style.horizontal.to_string().repeat(width),
        style.top_right
    )
}

fn render_character_box(config: &Config) -> String {
    let style = border_style(config.style);
    let title_width = config
        .title
        .as_ref()
        .map(|title| title.chars().count() + 2)
        .unwrap_or(0);
    let inner_width = config.width.max(title_width);

    let prepared = prepare_with_segments(&config.text, "1px Mono", None);
    let lines = layout_with_lines(&prepared, inner_width as f64, 1.0)
        .lines
        .into_iter()
        .map(|line| line.text)
        .collect::<Vec<_>>();

    let mut output = Vec::new();
    output.push(render_top_border(
        style,
        inner_width,
        config.title.as_deref(),
    ));

    for line in lines {
        output.push(format!(
            "{}{}{}",
            style.vertical,
            pad_to_width(&line, inner_width, config.align),
            style.vertical
        ));
    }

    output.push(format!(
        "{}{}{}",
        style.bottom_left,
        style.horizontal.to_string().repeat(inner_width),
        style.bottom_right
    ));

    output.join("\n")
}

fn main() {
    let config = parse_config();
    set_text_measurer(Arc::new(CharacterCellMeasurer));

    let box_art = render_character_box(&config);
    println!("{box_art}");

    set_text_measurer(Arc::new(HeuristicTextMeasurer));
}
