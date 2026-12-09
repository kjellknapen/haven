use super::{State, view};
use crate::bootstrap::FONTS;
use rune::{Env, Runtime};

pub(super) fn runtime(state: State, size: (f32, f32)) -> Runtime<State> {
    let mut runtime = Runtime::new(state, view, size, Env::default());
    for font in FONTS {
        runtime.add_font(font.to_vec());
    }
    runtime.set_font_families("Inter", "JetBrains Mono");
    runtime
}

#[test]
fn brand_fonts_are_loaded_and_tablet_cameras_stay_visible() {
    for size in [
        (1280.0, 800.0),
        (800.0, 1280.0),
        (390.0, 844.0),
        (360.0, 640.0),
    ] {
        let mut state = State::default();
        state.session.lock_baby_mode();
        let mut runtime = runtime(state, size);
        runtime.frame(0.0);
        runtime.settle_all();
        runtime.frame(0.0);
        let elements = runtime.elements();
        for index in 2..6 {
            let key = format!("camera-{index}");
            let camera = elements
                .iter()
                .find(|element| element.key.as_deref() == Some(&key))
                .unwrap();
            let [x, y, width, height] = camera.rect;
            assert!(
                x >= 0.0 && y >= 0.0 && x + width <= size.0 + 1.0 && y + height <= size.1 + 1.0,
                "{size:?}: {key} {:?}",
                camera.rect
            );
        }
        for (text, family) in [
            ("MONITORING", "Chakra Petch"),
            ("UNLOCK BABY MODE", "JetBrains Mono"),
            ("Cry detection is not connected", "JetBrains Mono"),
        ] {
            let element = elements
                .iter()
                .find(|element| element.text.as_deref() == Some(text))
                .unwrap();
            assert_eq!(
                element.text_style.as_ref().unwrap().family.as_deref(),
                Some(family)
            );
        }
    }
}

#[test]
fn camera_labels_are_inset_on_home_cameras_and_baby_pages() {
    use crate::companion::domain::session::Page;
    for page in [Page::Home, Page::Cameras, Page::Baby] {
        let mut state = State::default();
        state.session.navigate(page).unwrap();
        let mut runtime = runtime(state, (1280.0, 800.0));
        runtime.frame(0.0);
        runtime.settle_all();
        runtime.frame(0.0);
        let elements = runtime.elements();
        let camera = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("camera-2"))
            .unwrap();
        for key in [
            "camera-overlay-2-name",
            "camera-overlay-2-status",
            "camera-overlay-2-audio",
        ] {
            let label = elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap();
            assert!(label.rect[0] >= camera.rect[0] + 10.0, "{page:?}: {key}");
            assert!(
                label.rect[0] + label.rect[2] <= camera.rect[0] + camera.rect[2] - 10.0,
                "{page:?}: {key}"
            );
            assert!(label.rect[1] >= camera.rect[1] + 10.0, "{page:?}: {key}");
            assert!(
                label.rect[1] + label.rect[3] <= camera.rect[1] + camera.rect[3] - 10.0,
                "{page:?}: {key}"
            );
        }
    }
}

#[test]
fn focused_camera_reflows_and_only_connected_actions_accept_input() {
    for size in [
        (1280.0, 800.0),
        (1000.0, 700.0),
        (800.0, 1280.0),
        (390.0, 844.0),
        (360.0, 640.0),
    ] {
        let mut state = State::default();
        state.session.lock_baby_mode();
        state.focused = Some(2);
        state.live.name = Some("UPSTAIRS NURSERY BESIDE THE BEDROOM".into());
        state.live.status = Some(crate::camera::Status::Connecting);
        let mut runtime = runtime(state, size);
        runtime.frame(0.0);
        runtime.settle_all();
        runtime.frame(0.0);
        let elements = runtime.elements();
        for element in &elements {
            let [x, _, width, _] = element.rect;
            assert!(
                x >= 0.0 && x + width <= size.0 + 1.0,
                "{size:?}: {:?} {:?}",
                element.key,
                element.rect
            );
        }
        for key in [
            "camera-talk",
            "camera-lullaby",
            "camera-night-light",
            "camera-snapshot",
        ] {
            let action = elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap();
            assert!(!action.focusable);
            assert!(action.label.as_deref().unwrap().ends_with("not connected"));
            let [x, y, width, height] = action.rect;
            runtime.pointer_down(x + width / 2.0, y + height / 2.0);
            runtime.pointer_up(x + width / 2.0, y + height / 2.0);
        }
        assert_eq!(runtime.state.focused, Some(2));
        runtime.update(|_, tx| tx.scroll_to_bottom("baby-detail"));
        runtime.settle_all();
        runtime.frame(0.0);
        let (x, y) = runtime.find("camera-mute").unwrap();
        assert!(y < size.1);
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        runtime.frame(0.0);
        assert!(runtime.state.live.muted, "{size:?}");
    }
}

#[test]
fn phone_home_keeps_navigation_and_controls_inside_the_viewport() {
    let mut runtime = runtime(State::default(), (390.0, 844.0));
    runtime.frame(0.0);
    for element in runtime
        .elements()
        .iter()
        .filter(|element| element.role == "button" || element.role == "switch")
    {
        let [x, _, width, height] = element.rect;
        assert!(
            x >= 0.0 && x + width <= 391.0,
            "{:?}: {:?}",
            element.key,
            element.rect
        );
        assert!(height >= 48.0, "{:?}: {:?}", element.key, element.rect);
    }
    for key in ["home", "cameras", "baby", "controls"] {
        let (_, y) = runtime.find(key).unwrap();
        assert!(y < 844.0);
    }
}

#[test]
fn legacy_tablet_keeps_the_locked_grid_and_exit_control_visible() {
    let mut state = State::default();
    state.session.lock_baby_mode();
    let mut runtime = runtime(state, (800.0, 480.0));
    runtime.frame(0.0);
    runtime.frame(0.0);
    for key in ["camera-2", "camera-3", "camera-4", "camera-5", "unlock"] {
        let element = runtime
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap();
        let [x, y, width, height] = element.rect;
        assert!(
            x >= 0.0 && y >= 0.0 && x + width <= 801.0 && y + height <= 481.0,
            "{key}: {:?}",
            element.rect
        );
    }
    assert!(runtime.state.session.is_locked());
    assert_eq!(runtime.state.focused, None);
    let picture = runtime
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("camera-picture-2"))
        .unwrap();
    assert!(
        picture.visible[2] >= 32.0 && picture.visible[3] >= 24.0,
        "{:?}",
        picture.visible
    );
}

#[test]
fn desktop_home_controls_fit_without_scrolling() {
    let mut runtime = runtime(State::default(), (1440.0, 900.0));
    runtime.frame(0.0);
    let elements = runtime.elements();
    let controls = elements
        .iter()
        .find(|element| element.key.as_deref() == Some("home-controls"))
        .unwrap();
    assert!(controls.rect[1] + controls.rect[3] <= 900.0);
    assert!(controls.visible[3] >= controls.rect[3] - 1.0);
}

#[test]
#[ignore]
fn render_brand_previews() {
    use rune::render::cpu_boot::{CpuPainter, Scene, Target};
    std::fs::create_dir_all("target").unwrap();
    for (name, size, page) in [
        ("home", (1440.0, 900.0), "home"),
        ("phone", (390.0, 844.0), "home"),
        ("baby", (1280.0, 800.0), "baby"),
        ("baby-portrait", (800.0, 1280.0), "baby"),
        ("focus", (1280.0, 800.0), "focus"),
        ("focus-portrait", (800.0, 1280.0), "focus"),
        ("baby-phone", (390.0, 844.0), "baby"),
        ("focus-phone", (390.0, 844.0), "focus"),
        ("cameras", (1440.0, 900.0), "cameras"),
        ("controls", (1440.0, 900.0), "controls"),
        ("tablet-grid", (800.0, 480.0), "baby"),
        ("tablet-detail", (800.0, 480.0), "focus"),
        ("unlock", (1280.0, 800.0), "unlock"),
    ] {
        let mut state = State::default();
        state.clock = "14:08".into();
        if matches!(page, "baby" | "focus" | "unlock") {
            state.session.lock_baby_mode();
        } else if page == "cameras" {
            state.navigate(crate::companion::domain::session::Page::Cameras);
        } else if page == "controls" {
            state.navigate(crate::companion::domain::session::Page::Controls);
        }
        if page == "focus" {
            state.focused = Some(2);
        }
        if page == "unlock" {
            state.unlock_requested = true;
        }
        let mut runtime = runtime(state, size);
        runtime.frame(0.0);
        runtime.settle_all();
        runtime.frame(0.0);
        let mut painter = CpuPainter::new(4);
        painter.fill_masks(&mut runtime.text.atlas);
        let (width, height) = (size.0 as u32, size.1 as u32);
        let mut pixels = vec![0; width as usize * height as usize * 4];
        let scene = Scene::new(
            &runtime.instances,
            &runtime.text.atlas,
            &runtime.images,
            (width, height),
            runtime.clear_color(),
        )
        .srgb_blend(runtime.srgb_blend())
        .font_smoothing(runtime.font_smoothing());
        painter
            .paint(&scene, &mut Target::new(&mut pixels, width, height))
            .unwrap();
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        rune::render::write_png(
            std::path::Path::new(&format!("target/{name}.png")),
            width,
            height,
            &pixels,
        )
        .unwrap();
    }
}
