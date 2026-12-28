//! Browser adapter for Tidal bridges. The web renderer only needs projected
//! positions, not the native framebuffer or snapshots of all the tracers.
use super::*;
use std::cell::RefCell;

struct Encounter {
    world: World,
    points: Vec<[f32; 4]>,
}

impl Encounter {
    fn new() -> Self {
        let mut labs = Vec::new();
        catalog(&mut labs);
        let mut config = labs
            .into_iter()
            .find(|l| l.preset.key == "astro-merger")
            .unwrap()
            .preset;
        // Slow the encounter using the existing Pace control. Each browser
        // tick still runs all three drift-kick-drift substeps.
        config.values[3] = 0.20;
        let world = World::new(config);
        Self {
            points: Vec::with_capacity(world.bodies.len() + 1024),
            world,
        }
    }

    fn frame(&mut self, ticks: u32, gravity: f64, yaw: f64, pitch: f64) {
        let w = &mut self.world;
        w.c.values[0] = gravity;
        w.c.camera[0] = yaw;
        w.c.camera[1] = pitch;
        for _ in 0..ticks {
            step(w);
        }
        let camera = Camera::new(&w.c);
        let project = |x| ((camera.project(x) - CENTER) / 240.).as_vec2();
        self.points.clear();
        for (i, body) in w.bodies.iter().enumerate() {
            let q = project(body.x);
            // Packed xy, population, brightness seed. Negative seeds are
            // massive bodies, negative population marks a launch trail.
            let seed = if body.m > 0. {
                -body.m as f32
            } else {
                noise(i + 16000) as f32
            };
            self.points.push([q.x, q.y, body.tone, seed]);
            if i >= 2 && body.m > 0. {
                for (j, x) in body.trail.iter().enumerate() {
                    let q = project(*x);
                    self.points
                        .push([q.x, q.y, -1., j as f32 / body.trail.len() as f32]);
                }
            }
        }
    }
}

thread_local! {
    static SCENE: RefCell<Encounter> = RefCell::new(Encounter::new());
}

#[unsafe(no_mangle)]
pub extern "C" fn tidal_reset() {
    SCENE.with_borrow_mut(|s| *s = Encounter::new());
}

#[unsafe(no_mangle)]
pub extern "C" fn tidal_launch(x: f64, y: f64, end_x: f64, end_y: f64) -> bool {
    SCENE.with_borrow_mut(|s| {
        let count = s.world.bodies.len();
        launch(
            &mut s.world,
            &Stroke {
                tool: "Launch".into(),
                a: v(x, y),
                b: v(end_x, end_y),
                radius: 0.12,
                strength: 1.,
            },
        );
        s.world.bodies.len() > count
    })
}

// The caller reads this buffer synchronously, before the next simulation call.
#[unsafe(no_mangle)]
pub extern "C" fn tidal_frame(ticks: u32, gravity: f64, yaw: f64, pitch: f64) -> *const [f32; 4] {
    SCENE.with_borrow_mut(|s| {
        s.frame(ticks, gravity, yaw, pitch);
        s.points.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn tidal_count() -> usize {
    SCENE.with_borrow(|s| s.points.len())
}

#[test]
fn web_positions_match_native_camera_and_launch() {
    let mut scene = Encounter::new();
    let mut native = World::new(scene.world.c.clone());
    native.c.values[0] = 1.35;
    let [yaw, pitch, ..] = native.c.camera;
    for _ in 0..12 {
        native.advance();
    }
    scene.frame(12, 1.35, yaw, pitch);
    assert_eq!(scene.points.len(), 9602);
    for (point, body) in scene.points.iter().zip(&native.bodies) {
        let xy = Camera::new(&native.c).project(body.x);
        assert!((xy - CENTER - 240. * v(point[0] as f64, point[1] as f64)).length() < 0.0001);
    }
    tidal_frame(0, 1., 0.45, -0.26);
    assert!(tidal_launch(0.5, -0.25, 0.6, 0.2));
    tidal_frame(0, 1., 0.45, -0.26);
    SCENE.with_borrow(|s| assert_eq!(s.points.last().unwrap()[..2], [0.5, -0.25]));
    tidal_reset();
    tidal_frame(0, 1., yaw, pitch);
    assert_eq!(tidal_count(), 9602);
}
