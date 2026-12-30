//! A pelican that sleeps in the grass, for the places where nobody is around.
use gpui::{prelude::*, *};

const PELICAN: [&str; 21] = [
    ".............oooooo.................",
    "...........oobbccbboo...............",
    "........ooobbbccbbbbboo.............",
    ".......obbbbbccbbbbbbbbo............",
    "......obbbbbbbbbbbbbbbbbo...........",
    "......obbboooobcccccccccco..........",
    "......obbo...ocowwwwwwwwo...........",
    ".....owwwo....oowwwwwwwwo...........",
    "....owwwswo...owwwwewwwewooo........",
    ".....owswoooooowwwwweeeyyyyyoooo....",
    "..oooooowwwwwwwwwwwwwwwyyyyyyyyyoo..",
    ".owwwwwwwwwwwwwwssssppsyyyyyyyyyyyo.",
    "owwwwswwwwwwwwwwsssssskkkrrrrrrrko..",
    ".owwswwwwwwwwwwwwwwwwwkkkkkkkkkoo...",
    "..owsswwwwwwwwwwswwwwwokkkkkkoo.....",
    "..owwtttwwwwwwwsswwwwwookkkoo.......",
    "..owwsstttttsssssssswwo.ooo.........",
    "...ossssssssssssssssso..............",
    "....ossssssssssssssso...............",
    ".....ooosssssssssooo................",
    "........ooffffoffffo................",
];
/// Its eye, over the closed one, and where that is.
const AWAKE: [&str; 3] = ["wwoow", "wwovw", "wwoow"];
const EYE: (f32, f32) = (18., 7.);
const DREAM: [&str; 13] = [
    ".........zzzz",
    "...........z.",
    "..........z..",
    ".........zzzz",
    ".............",
    ".....zzz.....",
    "......z......",
    ".....zzz.....",
    ".............",
    "zzz..........",
    ".z...........",
    "zzz..........",
    ".............",
];

fn ink(point: char) -> Option<Hsla> {
    let color = match point {
        'o' | 'e' => 0x1a2148,
        'w' | 'v' => 0xf6f8ff,
        's' => 0xb9c6ef,
        't' => 0x8fa0d8,
        'y' => 0xffc04d,
        'k' | 'f' => 0xef8a2c,
        'r' => 0xc9611c,
        'p' => 0xff9db0,
        'b' => 0x3f7bff,
        'c' => 0xa9d2ff,
        'z' => 0xffe9a8,
        _ => return None,
    };
    Some(rgb(color).into())
}

fn paint(rows: &[&str], origin: Point<Pixels>, side: Pixels, window: &mut Window) {
    for (y, row) in rows.iter().enumerate() {
        for (x, point_ink) in row.chars().enumerate() {
            if let Some(color) = ink(point_ink) {
                let place = origin + point(side * x as f32, side * y as f32);
                window.paint_quad(fill(Bounds::new(place, size(side, side)), color));
            }
        }
    }
}

/// `rows` in points of `side`, taking only the room of the drawing.
fn drawing(rows: &'static [&'static str], side: Pixels) -> impl IntoElement + Styled {
    canvas(|_, _, _| {}, move |bounds, _, window, _| paint(rows, bounds.origin, side, window))
        .w(side * rows[0].len() as f32)
        .h(side * rows.len() as f32)
        .flex_shrink_0()
}

/// The pelican, which opens an eye while the pointer is over the element that has `group`.
pub fn pelican(group: impl Into<SharedString>, side: Pixels) -> Div {
    let group = group.into();
    let at = |x: f32, y: f32| div().absolute().left(side * x).top(side * y);
    let eye = at(EYE.0, EYE.1).opacity(0.).group_hover(group.clone(), |d| d.opacity(1.));
    let dream = at(PELICAN[0].len() as f32 - 2., 0.).group_hover(group, |d| d.opacity(0.));
    div()
        .relative()
        .child(drawing(&PELICAN, side))
        .child(eye.child(drawing(&AWAKE, side)))
        .child(dream.child(drawing(&DREAM, side)))
}

/// The night around it: some stars before the text, which is at the end, and the grass where it is.
pub fn night(radius: Pixels, side: Pixels) -> Div {
    let scene = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (width, height) = (bounds.size.width / side, bounds.size.height / side);
            let mut spot = |x: f32, y: f32, w: f32, h: f32, color: Hsla| {
                let place = bounds.origin + point(side * x.floor(), side * y.floor());
                window.paint_quad(fill(Bounds::new(place, size(side * w, side * h)), color));
            };
            for star in 0..16 {
                // Spread without a pattern that is seen, and always the same.
                let at = |step: f32| (star as f32 * step + 0.21).fract();
                let light = white().opacity(0.2 + 0.5 * at(0.37));
                spot((0.02 + 0.4 * at(0.618)) * width, at(0.414) * height * 0.7, 1., 1., light);
            }
            for blade in 0..width.ceil() as i32 {
                let tall = 1. + (blade * blade * 31 % 17 % 5) as f32 * 0.6;
                let green = if blade % 3 == 0 { 0x2f6b3a } else { 0x1f4d30 };
                spot(blade as f32, height - tall.floor(), 1., tall.ceil(), rgb(green).into());
            }
        },
    );
    div()
        .absolute()
        .inset_0()
        .rounded(radius)
        .clip_corners()
        .bg(linear_gradient(
            180.,
            linear_color_stop(rgb(0x0c1230), 0.),
            linear_color_stop(rgb(0x1c2a52), 1.),
        ))
        .child(scene.size_full())
}
