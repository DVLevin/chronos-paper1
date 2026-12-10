//! Chronos City — live viewer for the primordial soup.
//! A read-only window onto the deterministic core; watching never changes it.
//!   cargo run -p chronos_view --release -- --seed 123
//! Controls: space pause · . step · =/- speed · 1-8 layers · click inspect · R reload rules

use macroquad::prelude::*;

use chronos_core::{Config, World};

fn window_conf() -> Conf {
    Conf {
        window_title: "Chronos City — primordial soup".to_owned(),
        window_width: 1280,
        window_height: 900,
        high_dpi: true,
        ..Default::default()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Life,
    Energy,
    Hazard,
    Regions,
    Species,
    Integration,
    Carrion,
    Bonds,
}

impl Layer {
    fn name(self) -> &'static str {
        match self {
            Layer::Life => "Life",
            Layer::Energy => "Energy field",
            Layer::Hazard => "Hazard",
            Layer::Regions => "World DNA (regions)",
            Layer::Species => "Species",
            Layer::Integration => "Integration Λ (Φ-proxy)",
            Layer::Carrion => "Carrion (dead biomass)",
            Layer::Bonds => "Multicellularity (bonds/clusters)",
        }
    }
}

/// Heatmap for the integration index Λ ∈ [0,1]: dim slate → amber → hot red.
fn heat(v: f32) -> Color {
    let v = v.clamp(0.0, 1.0);
    Color::new(0.25 + 0.7 * v, 0.28 + 0.35 * v * (1.0 - v) * 2.0, 0.34 - 0.28 * v, 1.0)
}

const HUD_H: f32 = 92.0;

fn arg(flag: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|s| s == flag).and_then(|i| a.get(i + 1).cloned())
}
fn seed_arg() -> u64 {
    std::env::args().skip(1).find_map(|a| a.parse::<u64>().ok()).unwrap_or(123)
}

#[macroquad::main(window_conf)]
async fn main() {
    let seed = seed_arg();
    let rules = arg("--rules").unwrap_or_else(|| "rules/world.toml".to_string());
    let mut world = World::with_config(seed, Config::load_or_default(&rules));

    let mut paused = false;
    let mut tps: usize = 1;
    let mut layer = Layer::Life;
    let mut selected: Option<u32> = None;
    let mut show_chart = true;

    loop {
        if is_key_pressed(KeyCode::Space) { paused = !paused; }
        if is_key_pressed(KeyCode::Equal) { tps = (tps + 1).min(32); }
        if is_key_pressed(KeyCode::Minus) { tps = tps.saturating_sub(1).max(1); }
        if is_key_pressed(KeyCode::G) { show_chart = !show_chart; }
        if is_key_pressed(KeyCode::R) {
            world = World::with_config(seed, Config::load_or_default(&rules));
            selected = None;
        }
        if is_key_pressed(KeyCode::Key1) { layer = Layer::Life; }
        if is_key_pressed(KeyCode::Key2) { layer = Layer::Energy; }
        if is_key_pressed(KeyCode::Key3) { layer = Layer::Hazard; }
        if is_key_pressed(KeyCode::Key4) { layer = Layer::Regions; }
        if is_key_pressed(KeyCode::Key5) { layer = Layer::Species; }
        if is_key_pressed(KeyCode::Key6) { layer = Layer::Integration; }
        if is_key_pressed(KeyCode::Key7) { layer = Layer::Carrion; }
        if is_key_pressed(KeyCode::Key8) { layer = Layer::Bonds; }
        let step_once = is_key_pressed(KeyCode::Period);

        if !paused {
            for _ in 0..tps { world.step(); }
        } else if step_once {
            world.step();
        }

        let (wf, hf) = (world.cfg.width as f32, world.cfg.height as f32);
        let avail_w = screen_width();
        let avail_h = screen_height() - HUD_H;
        let s = (avail_w / wf).min(avail_h / hf); // pixels per world unit
        let ox = (avail_w - wf * s) * 0.5;
        let oy = (avail_h - hf * s) * 0.5;

        // click → inspect nearest cell
        if is_mouse_button_pressed(MouseButton::Left) {
            let (mx, my) = mouse_position();
            let wx = (mx - ox) / s;
            let wy = (my - oy) / s;
            if wx >= 0.0 && wy >= 0.0 && wx < wf && wy < hf {
                let mut best = None;
                let mut bd = f32::MAX;
                for c in &world.cells {
                    if !c.alive { continue; }
                    let d = (c.x - wx).powi(2) + (c.y - wy).powi(2);
                    if d < bd { bd = d; best = Some(c.id); }
                }
                if bd < 25.0 { selected = best; }
            }
        }

        clear_background(Color::new(0.04, 0.05, 0.08, 1.0));

        // background field layers (per tile)
        let (w, h) = (world.cfg.width, world.cfg.height);
        if matches!(layer, Layer::Energy | Layer::Hazard | Layer::Regions | Layer::Life | Layer::Carrion) {
            for y in 0..h {
                for x in 0..w {
                    let i = y * w + x;
                    let c = match layer {
                        Layer::Energy => {
                            let e = (world.energy[i] / 1.2).clamp(0.0, 1.0);
                            Color::new(0.05, 0.3 * e + 0.05, 0.12 * e + 0.03, 1.0)
                        }
                        Layer::Carrion => {
                            // dead biomass — amber/ochre, brightening with the pile
                            let cn = (world.carrion[i] / world.cfg.carrion_cap).clamp(0.0, 1.0);
                            Color::new(0.06 + 0.55 * cn, 0.05 + 0.34 * cn, 0.04, 1.0)
                        }
                        Layer::Regions => {
                            let r = world.regions[world.region_of[i] as usize];
                            Color::new(
                                0.06 + r.mutation_radiation * 0.18,
                                0.06 + r.energy_richness * 0.22,
                                0.10,
                                1.0,
                            )
                        }
                        Layer::Hazard => {
                            let hz = (world_hazard(&world, x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                            Color::new(0.06 + hz * 0.5, 0.05, 0.06, 1.0)
                        }
                        _ => {
                            // Life: faint energy so you see where food is
                            let e = (world.energy[i] / 1.2).clamp(0.0, 1.0);
                            Color::new(0.05, 0.10 + 0.14 * e, 0.07, 1.0)
                        }
                    };
                    draw_rectangle(ox + x as f32 * s, oy + y as f32 * s, s + 0.6, s + 0.6, c);
                }
            }
        }

        // integration layer: compute Λ per cell once (read-only), color by heatmap
        let integ = if layer == Layer::Integration {
            Some(world.integration_per_cell())
        } else {
            None
        };

        // affordance D: draw bonds as amber links (Bonds layer), under the cells
        if layer == Layer::Bonds {
            let mut id_to_idx = std::collections::HashMap::new();
            for (i, c) in world.cells.iter().enumerate() {
                if c.alive { id_to_idx.insert(c.id, i); }
            }
            let (wf, hf) = (world.cfg.width as f32, world.cfg.height as f32);
            for c in world.cells.iter().filter(|c| c.alive) {
                for &pid in &c.bonds {
                    if let Some(&j) = id_to_idx.get(&pid) {
                        let o = &world.cells[j];
                        if o.id > c.id && (o.x - c.x).abs() < wf * 0.5 && (o.y - c.y).abs() < hf * 0.5 {
                            draw_line(ox + c.x * s, oy + c.y * s, ox + o.x * s, oy + o.y * s, 1.5,
                                Color::new(0.92, 0.74, 0.34, 0.7));
                        }
                    }
                }
            }
        }

        // cells, drawn in their genetic colour (or species hue / integration heat)
        for (i, c) in world.cells.iter().enumerate() {
            if !c.alive { continue; }
            let px = ox + c.x * s;
            let py = oy + c.y * s;
            let r = (c.genome.size * s * 0.55).max(1.5);
            let col = match layer {
                Layer::Species => {
                    let hue = (c.species as f32 * 0.111).fract();
                    hsv(hue, 0.7, 0.95)
                }
                Layer::Integration => heat(integ.as_ref().map(|l| l[i]).unwrap_or(0.0)),
                Layer::Bonds => {
                    if c.bonds.is_empty() {
                        Color::new(0.24, 0.26, 0.30, 1.0) // solo cell — dim
                    } else {
                        let hue = (c.cluster.wrapping_mul(2_654_435_761) as f32 / u32::MAX as f32).fract();
                        hsv(hue, 0.75, 0.97) // clustered — bright, coloured by cluster id
                    }
                }
                _ => Color::new(c.genome.col_r, c.genome.col_g, c.genome.col_b, 1.0),
            };
            draw_circle(px, py, r, col);
            // armed cells (attack gene) get a faint red rim; brighter when actually hunting
            if layer != Layer::Integration && c.genome.attack > 0.5 {
                let hot = if c.last_feed == 1 { 1.0 } else { 0.55 };
                draw_circle_lines(px, py, r + 1.0, 1.0, Color::new(0.9, 0.2, 0.2, hot));
            }
            // v6 Stage C: a body's evolved SENSORIUM — draw each sensor part's cone (look
            // direction + aperture + costed reach). Faint amber so the population's "eyes" glow
            // without clutter; the directional (narrow) vs 360 (wide) split becomes visible.
            if c.genome.morph.active_count() > 0 {
                let heading = c.genome.morph.heading;
                for p in &c.genome.morph.parts {
                    if !p.active || p.ptype != chronos_core::morph::PT_SENSOR { continue; }
                    let reach = (p.range as f32 / 65536.0).min(8.0) * s;
                    if reach <= 0.5 { continue; }
                    let look = (p.angle.wrapping_add(heading) as f32 / 65536.0) * std::f32::consts::TAU;
                    let half = (p.aperture as f32 / 65536.0) * std::f32::consts::TAU;
                    let cc = Color::new(0.96, 0.74, 0.26, 0.28);
                    for a in [look - half, look, look + half] {
                        draw_line(px, py, px + reach * a.cos(), py + reach * a.sin(), 1.0, cc);
                    }
                }
            }
        }

        if let Some(id) = selected {
            if let Some(c) = world.cells.iter().find(|c| c.id == id && c.alive) {
                draw_circle_lines(ox + c.x * s, oy + c.y * s, 8.0, 2.0, WHITE);
                inspector(c);
            } else {
                selected = None;
            }
        }

        if show_chart {
            trait_chart(&world);
        }

        hud(&world, layer, paused, tps);
        next_frame().await;
    }
}

/// P0-B — live trait-over-time panel (top-right). Stacked trophic composition
/// (producers green · grazers yellow · predators red) scaled to peak pop, with
/// the mean-diet trend overlaid white. This is the "see the food web persist or
/// collapse" instrument — reads `world.history`, never touches the sim.
fn trait_chart(world: &chronos_core::World) {
    let h = &world.history;
    if h.len() < 2 { return; }
    let (pw, ph) = (380.0f32, 150.0f32);
    let x0 = screen_width() - pw - 14.0;
    let y0 = 14.0;
    draw_rectangle(x0, y0, pw, ph + 30.0, Color::new(0.04, 0.05, 0.08, 0.9));
    draw_rectangle_lines(x0, y0, pw, ph + 30.0, 1.0, Color::new(0.35, 0.38, 0.46, 1.0));
    draw_text("trophic composition over time", x0 + 10.0, y0 + 18.0, 17.0, Color::new(0.8, 0.85, 0.92, 1.0));

    let n = h.len();
    let max_pop = h.iter().map(|s| s.pop).max().unwrap_or(1).max(1) as f32;
    let plot_x = x0 + 6.0;
    let plot_y = y0 + 26.0;
    let plot_w = pw - 12.0;
    let plot_h = ph - 6.0;
    let bw = (plot_w / n as f32).max(1.0);

    for (i, s) in h.iter().enumerate() {
        let bx = plot_x + i as f32 * (plot_w / n as f32);
        let total = (s.pop.max(1)) as f32;
        let scale = plot_h * (total / max_pop); // bar height ∝ population
        let fed = (s.producers + s.predators + s.scavengers).max(1) as f32;
        let (fp, fs, fr) = (
            s.producers as f32 / fed,
            s.scavengers as f32 / fed,
            s.predators as f32 / fed,
        );
        let hp = scale * fp;
        let hs = scale * fs;
        let hr = scale * fr;
        let mut yy = plot_y + plot_h;
        // predators (red) at bottom, scavengers (yellow), producers (green) on top
        draw_rectangle(bx, yy - hr, bw, hr, Color::new(0.85, 0.25, 0.22, 1.0));
        yy -= hr;
        draw_rectangle(bx, yy - hs, bw, hs, Color::new(0.85, 0.78, 0.30, 1.0));
        yy -= hs;
        draw_rectangle(bx, yy - hp, bw, hp, Color::new(0.35, 0.75, 0.40, 1.0));
    }

    // mean body-size trend (white line, normalized 0..4)
    for i in 1..n {
        let x1 = plot_x + (i - 1) as f32 * (plot_w / n as f32);
        let x2 = plot_x + i as f32 * (plot_w / n as f32);
        let y1 = plot_y + plot_h - (h[i - 1].mean_size / 4.0).min(1.0) * plot_h;
        let y2 = plot_y + plot_h - (h[i].mean_size / 4.0).min(1.0) * plot_h;
        draw_line(x1, y1, x2, y2, 1.5, Color::new(0.95, 0.95, 1.0, 0.9));
    }

    let last = h[n - 1];
    draw_text(
        &format!("pop {}  photo{} pred{} scav{}  size {:.2}", last.pop, last.producers, last.predators, last.scavengers, last.mean_size),
        x0 + 10.0, y0 + ph + 22.0, 15.0, Color::new(0.7, 0.75, 0.82, 1.0),
    );
}

fn world_hazard(world: &World, x: f32, y: f32) -> f32 {
    let (wf, hf) = (world.cfg.width as f32, world.cfg.height as f32);
    let i = (y.floor() as usize % world.cfg.height) * world.cfg.width + (x.floor() as usize % world.cfg.width);
    let mut haz = world.regions[world.region_of[i] as usize].toxicity;
    for &(hx, hy, r, st) in &world.hazards {
        let mut dx = (x - hx).abs();
        let mut dy = (y - hy).abs();
        if dx > wf * 0.5 { dx = wf - dx; }
        if dy > hf * 0.5 { dy = hf - dy; }
        let d = (dx * dx + dy * dy).sqrt();
        if d < r { haz += st * (1.0 - d / r); }
    }
    haz
}

fn hsv(h: f32, s: f32, v: f32) -> Color {
    let h = (h.fract() + 1.0).fract() * 6.0;
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Color::new(r + m, g + m, b + m, 1.0)
}

fn inspector(c: &chronos_core::Cell) {
    let (x, y) = (14.0, 14.0);
    draw_rectangle(x, y, 270.0, 150.0, Color::new(0.04, 0.05, 0.08, 0.9));
    draw_rectangle_lines(x, y, 270.0, 150.0, 1.0, Color::new(0.4, 0.4, 0.5, 1.0));
    draw_circle(x + 24.0, y + 28.0, 9.0, Color::new(c.genome.col_r, c.genome.col_g, c.genome.col_b, 1.0));
    draw_text(&format!("cell #{}  species {}", c.id, c.species), x + 40.0, y + 33.0, 19.0, WHITE);
    draw_text(&format!("energy {:.2}   age {}   size {:.2}", c.energy, c.age, c.genome.size), x + 12.0, y + 58.0, 17.0, WHITE);
    let feed = match c.last_feed { 1 => "predation", 2 => "scavenge", 0 => "photosynthesis", _ => "nothing" };
    draw_text(&format!("attack {:.2}   membrane {:.2}", c.genome.attack, c.genome.membrane), x + 12.0, y + 80.0, 17.0, Color::new(0.7, 0.85, 0.7, 1.0));
    draw_text(&format!("fed by: {}", feed), x + 12.0, y + 100.0, 17.0, Color::new(0.95, 0.7, 0.6, 1.0));
    draw_text(
        &format!("brain: {} nodes / {} conns", c.genome.brain.n_nodes, c.genome.brain.conns.iter().filter(|k| k.enabled).count()),
        x + 12.0, y + 122.0, 17.0, Color::new(0.7, 0.8, 0.95, 1.0),
    );
    draw_text(&format!("mutation {:.2}   learning {:.2}", c.genome.mutation_rate, c.genome.learning_rate), x + 12.0, y + 142.0, 15.0, Color::new(0.7, 0.7, 0.78, 1.0));
}

fn hud(world: &World, layer: Layer, paused: bool, tps: usize) {
    let y0 = screen_height() - HUD_H;
    draw_rectangle(0.0, y0, screen_width(), HUD_H, Color::new(0.03, 0.04, 0.06, 0.95));
    draw_line(0.0, y0, screen_width(), y0, 1.0, Color::new(0.2, 0.22, 0.28, 1.0));
    let yr = world.tick / world.cfg.year_len;
    draw_text(
        &format!(
            "tick {:>7}   year {:>3}   pop {:>5}   species {:>4}   max-brain {:>3}   predations {:>7}   {} fps",
            world.tick, yr, world.alive_count(), world.stats.species, world.stats.max_brain, world.stats.predations, get_fps()
        ),
        14.0, y0 + 28.0, 21.0, WHITE,
    );
    let mode = if paused { "PAUSED".to_string() } else { format!("{}x", tps) };
    let integ = world.history.last().map(|s| s.integration).unwrap_or(0.0);
    draw_text(
        &format!("layer [{}]   speed {}   integration Λ {:.2}   (red rim = evolved predator)", layer.name(), mode, integ),
        14.0, y0 + 54.0, 18.0, Color::new(0.85, 0.78, 0.55, 1.0),
    );
    draw_text(
        "space pause  . step  =/- speed  1 Life 2 Energy 3 Hazard 4 World-DNA 5 Species 6 Integration  G chart  click inspect  R reload",
        14.0, y0 + 80.0, 16.0, Color::new(0.5, 0.55, 0.62, 1.0),
    );
}
