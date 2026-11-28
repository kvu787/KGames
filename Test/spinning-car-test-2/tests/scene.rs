// SpinningCarTest2 without a window: where the car is over time, the card
// out of its path, and frames drawn offscreen with the GPU, as the window
// draws them. Test/meshes tests the car mesh.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use graphics::{AdapterChoice, Gpu, Image, Offscreen, write_png};
use gui_2::font::{Font, glyphs_path, mapping_path};
use gui_2::layout::{PADDING, WINDOW_HEIGHT, WINDOW_WIDTH};
use gui_2::perf_bar::{bar_height, content_top};
use gui_2::performance::{Performance, Summary};
use gui_2::theme::{BLACK, WHITE};
use gui_2::{Card, Environment, FrameInput, Interface, Key, Modifiers, Press, Program, Rect, Theme};
use spinning_car_test_2::scene::{BACKGROUND, Bounds, CUBE_COLOR, GROUND_COLOR, SPHERE_CENTER, SPHERE_RADIUS, VIEW_HEIGHT, car_on_screen, car_placement, to_screen};
use spinning_car_test_2::settings::SceneSettings;
use spinning_car_test_2::spinning_car::{DESCRIPTION, SpinningCar, TITLE, card_lines};

fn font() -> Font {
    Font::load(&glyphs_path(), &mapping_path()).unwrap()
}

// What the card says about a computer whose names are long.
fn environment() -> Environment {
    Environment {
        gpu: "NVIDIA GeForce RTX 4090 Laptop GPU".to_string(),
        display: "CVVNY2".to_string(),
        display_name: "DELL U2723QE".to_string(),
        vertical_sync: true,
    }
}

fn near(actual: (f32, f32), expected: (f32, f32)) -> bool {
    (actual.0 - expected.0).abs() < 1e-5 && (actual.1 - expected.1).abs() < 1e-5
}

#[test]
fn the_car_goes_from_the_middle_to_7_then_to_minus_7_and_back() {
    for (seconds, expected) in [
        (0.0, (0.0, 0.0)),
        (0.5, (4.0, FRAC_PI_4)),
        (0.875, (7.0, 0.875 * FRAC_PI_2)),
        (1.75, (0.0, 1.75 * FRAC_PI_2)),
        (2.625, (-7.0, 2.625 * FRAC_PI_2)),
        // A cycle after 0.5 seconds, the car is back at 4, and after a whole
        // turn, it starts over.
        (4.0, (4.0, 0.0)),
    ] {
        let placement = car_placement(seconds, false);
        assert!(near(placement, expected), "at {seconds} s, {placement:?} isn't {expected:?}");
    }
    // 3.5 seconds is a whole cycle of 28 units at 8 units a second.
    for seconds in [0.3, 1.1, 2.9] {
        assert!((car_placement(seconds, false).0 - car_placement(seconds + 3.5, false).0).abs() < 1e-5);
    }
}

#[test]
fn a_stationary_car_stays_in_the_middle_facing_plus_x() {
    for seconds in [0.0, 1.0, 123.4] {
        assert_eq!(car_placement(seconds, true), (0.0, FRAC_PI_2));
    }
}

#[test]
fn the_card_says_what_spinning_car_test_s_does() {
    let summary = Summary {
        frames_per_second: 144.0,
        frame_time: 6.944,
        ..Summary::default()
    };
    let lines = card_lines(&summary, &environment(), false);
    assert_eq!(
        lines,
        [
            TITLE,
            DESCRIPTION,
            "Frame rate = 144 frames a second, 6.94 ms each",
            "GPU = NVIDIA GeForce RTX 4090 Laptop GPU",
            "Display = CVVNY2 DELL U2723QE",
            "Car = Moving",
            "F2 = Hide this | F9 = Theme | F10 = VSync",
            "S = Stationary car",
        ]
    );
    let lines = card_lines(&Summary::default(), &environment(), true);
    assert_eq!((lines[2].as_str(), lines[5].as_str()), ("Frame rate = Measuring", "Car = Stationary"));
}

// How far apart the rectangles are: less than 0 if they overlap.
fn gap(a: Bounds, b: Rect) -> f32 {
    let (left, top, right, bottom) = (b.left as f32, b.top as f32, b.right as f32, b.bottom as f32);
    (left - a.right).max(a.left - right).max(top - a.bottom).max(a.top - bottom)
}

#[test]
fn the_card_is_at_the_bottom_left_out_of_the_car_s_path() {
    let font = font();
    let lines = card_lines(&Summary::default(), &environment(), false);
    let card = Card { lines: &lines }.bottom_left(&font, WINDOW_HEIGHT);
    assert_eq!((card.left, card.bottom), (PADDING, WINDOW_HEIGHT - PADDING));
    let (width, height) = (WINDOW_WIDTH as f32, WINDOW_HEIGHT as f32);
    // Every place and turn of the car comes in 28 seconds, 8 of its 3.5-second
    // trips and 7 of its 4-second turns.
    let mut closest = f32::MAX;
    for frame in 0..(28 * 60) {
        let placement = car_placement(frame as f64 / 60.0, false);
        closest = closest.min(gap(car_on_screen(placement, width, height), card));
    }
    closest = closest.min(gap(car_on_screen(car_placement(0.0, true), width, height), card));
    assert!(closest > 50.0, "the car comes within {closest} pixels of the card");
    // Nor does the card cover the sphere.
    let [x, y] = to_screen(SPHERE_CENTER, width, height);
    let radius = SPHERE_RADIUS * height / VIEW_HEIGHT;
    let sphere = Bounds {
        left: x - radius,
        top: y - radius,
        right: x + radius,
        bottom: y + radius,
    };
    assert!(gap(sphere, card) > 50.0);
}

// A frame of the test, offscreen, as the window draws it: the frame that
// presses S, with the car stationary in it.
fn draw(gpu: &mut Gpu, interface: &mut Interface, car: &mut SpinningCar, presses: Vec<Press>) -> Image {
    let input: FrameInput = interface.begin_frame(1.0, presses);
    car.update(&input);
    let mut offscreen = Offscreen::new(gpu, WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32, [0.0, 0.0, 0.0, 1.0]).unwrap();
    let frame = offscreen.begin().unwrap();
    interface.draw(gpu, &frame, car, &[]).unwrap();
    offscreen.finish(gpu, frame).unwrap()
}

fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).take(3).all(|(a, b)| (*a as i32 - b as i32).abs() <= 2)
}

fn rgb(image: &Image, x: i32, y: i32) -> [u8; 3] {
    let [r, g, b, _] = image.pixel(x as u32, y as u32);
    [r, g, b]
}

#[test]
fn a_frame_draws_the_scene_under_the_perf_bar_and_the_card() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut interface = Interface::new(font(), Theme::Light, environment(), Performance::without_latency("none in a test"));
    interface.prepare(&mut gpu).unwrap();
    let mut car = SpinningCar::new(SceneSettings::default());
    car.prepare(&mut gpu).unwrap();
    let image = draw(&mut gpu, &mut interface, &mut car, vec![Press::new(Key::S, Modifiers::NONE)]);
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/TestOutput");
    std::fs::create_dir_all(&folder).unwrap();
    write_png(&folder.join("SpinningCarTest2.png"), &image).unwrap();
    assert_eq!((image.width, image.height), (WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32));
    let (width, height) = (WINDOW_WIDTH as f32, WINDOW_HEIGHT as f32);

    // The PerfBar, white, over the line under it, black.
    let font = &interface.font;
    assert_eq!(rgb(&image, WINDOW_WIDTH - 1, 0), WHITE);
    assert_eq!(rgb(&image, WINDOW_WIDTH - 1, bar_height(font)), BLACK);
    // The background, at the top right corner under the PerfBar, which
    // nothing covers.
    let background = BACKGROUND.map(|channel| (channel * 255.0).round() as u8);
    let corner = image.pixel(WINDOW_WIDTH as u32 - 10, content_top(font) as u32 + 10);
    assert!(close(corner, background), "{corner:?}");
    // The sphere, in its dark blue, under the light at its middle.
    let [x, y] = to_screen(SPHERE_CENTER, width, height);
    let below = y + SPHERE_RADIUS * height / VIEW_HEIGHT * 0.6;
    let [red, green, blue, _] = image.pixel(x as u32, below as u32);
    assert!(blue > green && green > red, "{:?}", [red, green, blue]);
    // The cube, unlit, in its one color on its top and on its +X side, and
    // the ground in its, behind the cube, away from the car.
    for (point, color) in [([0.0, 1.0, -1.5], CUBE_COLOR), ([0.5, 0.5, -1.5], CUBE_COLOR), ([-2.0, 0.0, -2.0], GROUND_COLOR)] {
        let [x, y] = to_screen(point, width, height);
        let drawn = image.pixel(x as u32, y as u32);
        let expected = color.map(|channel| (channel * 255.0).round() as u8);
        assert!(drawn.iter().zip(expected).take(3).all(|(a, b)| a.abs_diff(b) <= 1), "{drawn:?} at {point:?}, not {expected:?}");
    }
    // The car, stationary in the middle on the frame that pressed S, in its
    // blue, in front of the ground's green.
    assert_eq!(car.placement, (0.0, FRAC_PI_2));
    let [x, y] = car_on_screen(car.placement, width, height).center();
    let [red, green, blue, _] = image.pixel(x as u32, y as u32);
    assert!(blue > green && blue > red, "{:?}", [red, green, blue]);
    // The card, at the bottom left, with its black border and white inside,
    // saying that the car is stationary, on that frame too.
    let card = car.card.unwrap();
    assert_eq!((card.left, card.bottom), (PADDING, WINDOW_HEIGHT - PADDING));
    assert_eq!(rgb(&image, card.left, card.top), BLACK);
    assert_eq!(rgb(&image, card.right - 1, card.bottom - 1), BLACK);
    assert_eq!(rgb(&image, card.right - 2, card.top + 1), WHITE);
    let lines = card_lines(interface.performance.summary(), &interface.environment, true);
    assert_eq!(card, Card { lines: &lines }.bottom_left(font, WINDOW_HEIGHT));

    // F2 hides it on the frame that presses it.
    draw(&mut gpu, &mut interface, &mut car, vec![Press::new(Key::F2, Modifiers::NONE)]);
    assert_eq!(car.card, None);
}
