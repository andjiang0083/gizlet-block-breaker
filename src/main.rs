mod audio;

use std::collections::VecDeque;
use std::ffi::CString;

use audio::Audio;
use gizlet_device_input::{Button, Input};
use raylib_sys as ffi;

const START_LIVES: u32 = 3;
const MAX_LIVES: u32 = 5;
const DROP_CHANCE: f32 = 0.35;

// Level patterns: '.' = empty, '1'/'2'/'3' = brick hit points.
const LEVELS: &[(&str, &[&str])] = &[
    (
        "WARM-UP",
        &[
            "1111111111",
            "1111111111",
            "1111111111",
            "1111111111",
            "1111111111",
        ],
    ),
    (
        "CHECKER",
        &[
            "1212121212",
            "2121212121",
            "1212121212",
            "2121212121",
            "1212121212",
        ],
    ),
    (
        "PYRAMID",
        &[
            "...1111...",
            "..111111..",
            ".11122211.",
            "1122222211",
            "1112222211",
        ],
    ),
    (
        "FORTRESS",
        &[
            "3222222223",
            "2111111112",
            "2111111112",
            "2111111112",
            "3222222223",
        ],
    ),
    (
        "BLAZE",
        &[
            "3332222223",
            "3221111123",
            "3211111123",
            "3221111123",
            "3332222223",
        ],
    ),
    (
        "MINEFIELD",
        &[
            "X112211X11",
            "111X21111X",
            "X2111112X1",
            "11211X1121",
            "X11X2111X1",
        ],
    ),
    (
        "VAULT",
        &[
            "SSSSSSSSSS",
            "S11111111S",
            "S12222222S",
            "S11111111S",
            "SSSSSSSSSS",
        ],
    ),
    (
        "GOLD RUSH",
        &[
            "B1B1B1B1B1",
            "1B1B1B1B1B",
            "B1B1B1B1B1",
            "1B1B1B1B1B",
            "B1B1B1B1B1",
        ],
    ),
    (
        "SPIKE",
        &[
            "XSSXSSXSSX",
            "S11111111S",
            "X11111111X",
            "S11111111S",
            "XSSXSSXSSX",
        ],
    ),
    (
        "OVERDRIVE",
        &[
            "333X333X33",
            "3X333333X3",
            "3333333333",
            "3X333333X3",
            "333X333X33",
        ],
    ),
];

// Bonus round: a diamond of gold bricks. All 1-hit, 30 points,
// guaranteed power-up drop.
const BONUS_PATTERN: &[&str] = &[
    "....B.....",
    "...BBB....",
    "..BBBBB...",
    "...BBB....",
    "....B.....",
];

#[derive(Clone, Copy, PartialEq)]
enum PowerKind {
    Wide,
    Multi,
    Slow,
    Fire,
    Life,
}

struct Ball {
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    trail: VecDeque<(f32, f32)>,
}

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max_life: f32,
    size: f32,
    r: u8,
    g: u8,
    b: u8,
}

struct Popup {
    x: f32,
    y: f32,
    text: String,
    life: f32,
    r: u8,
    g: u8,
    b: u8,
}

struct PowerUp {
    x: f32,
    y: f32,
    vy: f32,
    kind: PowerKind,
}

#[derive(Clone, Copy)]
struct Layout {
    brick_w: f32,
    brick_h: f32,
    gap: f32,
    margin: f32,
    top: f32,
    paddle_w: f32,
    paddle_h: f32,
    paddle_y: f32,
    ball_r: f32,
}

fn layout(sw: f32, sh: f32, cols: usize) -> Layout {
    let margin = (sw * 0.03).clamp(10.0, 24.0);
    let gap = (sw * 0.006).clamp(3.0, 6.0);
    let brick_w = (sw - 2.0 * margin - (cols as f32 - 1.0) * gap) / cols as f32;
    Layout {
        brick_w,
        brick_h: (brick_w * 0.38).clamp(12.0, 30.0),
        gap,
        margin,
        top: (sh * 0.12).clamp(36.0, 90.0),
        paddle_w: (sw * 0.16).clamp(56.0, 150.0),
        paddle_h: 14.0,
        paddle_y: sh - 44.0,
        ball_r: (sw * 0.012).clamp(6.0, 12.0),
    }
}

fn brick_rect(l: &Layout, row: usize, col: usize) -> (f32, f32, f32, f32) {
    (
        l.margin + col as f32 * (l.brick_w + l.gap),
        l.top + row as f32 * (l.brick_h + l.gap),
        l.brick_w,
        l.brick_h,
    )
}

fn color(r: u8, g: u8, b: u8) -> ffi::Color {
    ffi::Color { r, g, b, a: 255 }
}

fn color_a(r: u8, g: u8, b: u8, a: u8) -> ffi::Color {
    ffi::Color { r, g, b, a }
}

fn draw_text(text: &str, x: i32, y: i32, size: i32, c: ffi::Color) {
    if let Ok(s) = CString::new(text) {
        unsafe { ffi::DrawText(s.as_ptr(), x, y, size, c) };
    }
}

fn text_width(text: &str, size: i32) -> i32 {
    if let Ok(s) = CString::new(text) {
        unsafe { ffi::MeasureText(s.as_ptr(), size) }
    } else {
        0
    }
}

fn brick_color(hp: u8) -> (u8, u8, u8) {
    match hp {
        1 => (0, 229, 255),   // cyan
        2 => (255, 0, 200),   // magenta
        3 => (255, 140, 0),   // orange
        4 => (255, 40, 40),   // explosive red
        5 => (255, 210, 60),  // gold
        _ => (150, 160, 175), // steel
    }
}

fn serve_ball(sw: f32, sh: f32) -> Ball {
    let dir = 0.35f32;
    let len = (1.0 + dir * dir).sqrt();
    Ball {
        x: sw / 2.0,
        y: sh * 0.62,
        dx: dir / len,
        dy: -1.0 / len,
        trail: VecDeque::new(),
    }
}

fn parse_rows(rows: &[&str]) -> (Vec<Vec<u8>>, Vec<Vec<u8>>, usize) {
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(10);
    let mut hp = Vec::new();
    let mut max_hp = Vec::new();
    for row in rows {
        let mut hrow = Vec::new();
        let mut mrow = Vec::new();
        for ch in row.chars() {
            let v = match ch {
                '1' => 1,
                '2' => 2,
                '3' => 3,
                'X' => 4, // explosive: one hit, blasts neighbours
                'B' => 5, // gold: one hit, 30 points, always drops a power-up
                'S' => 9, // steel: indestructible
                _ => 0,
            };
            hrow.push(v);
            mrow.push(v);
        }
        while hrow.len() < cols {
            hrow.push(0);
            mrow.push(0);
        }
        hp.push(hrow);
        max_hp.push(mrow);
    }
    (hp, max_hp, cols)
}

fn load_level(idx: usize) -> (Vec<Vec<u8>>, Vec<Vec<u8>>, usize) {
    parse_rows(LEVELS[idx].1)
}

fn load_bonus() -> (Vec<Vec<u8>>, Vec<Vec<u8>>, usize) {
    parse_rows(BONUS_PATTERN)
}

struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f32 {
        // xorshift32
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x.max(1);
        (self.0 % 10000) as f32 / 10000.0
    }
}

fn spawn_burst(
    parts: &mut Vec<Particle>,
    rng: &mut Rng,
    x: f32,
    y: f32,
    rgb: (u8, u8, u8),
    count: usize,
    speed: f32,
) {
    for _ in 0..count {
        let ang = rng.next() * std::f32::consts::TAU;
        let sp = speed * (0.3 + 0.7 * rng.next());
        parts.push(Particle {
            x,
            y,
            vx: ang.cos() * sp,
            vy: ang.sin() * sp - speed * 0.4,
            life: 0.35 + 0.35 * rng.next(),
            max_life: 0.7,
            size: 2.0 + 3.0 * rng.next(),
            r: rgb.0,
            g: rgb.1,
            b: rgb.2,
        });
    }
}

fn eff_paddle_w(base: f32, wide_t: f32) -> f32 {
    base * if wide_t > 0.0 { 1.6 } else { 1.0 }
}

fn neon_text(text: &str, x: i32, y: i32, size: i32, rgb: (u8, u8, u8)) {
    // Magenta shadow, then bright main color.
    draw_text(text, x + 2, y + 2, size, color_a(255, 0, 160, 140));
    draw_text(text, x, y, size, color(rgb.0, rgb.1, rgb.2));
}

fn glow_rect(x: f32, y: f32, w: f32, h: f32, rgb: (u8, u8, u8), expand: f32, alpha: u8) {
    unsafe {
        ffi::DrawRectangle(
            (x - expand) as i32,
            (y - expand) as i32,
            (w + expand * 2.0) as i32,
            (h + expand * 2.0) as i32,
            color_a(rgb.0, rgb.1, rgb.2, alpha),
        );
    }
}

/// Cyberpunk backdrop: gradient sky, synthwave sun, perspective grid floor,
/// and ambient dust drifting upward.
fn draw_background(sw: f32, sh: f32, now: f64, dust: &[(f32, f32, f32, f32)]) {
    unsafe {
        ffi::DrawRectangleGradientV(0, 0, sw as i32, sh as i32, color(24, 4, 48), color(0, 36, 52));
        // Synthwave sun with growing stripe cuts.
        let sx = sw * 0.72;
        let sy = sh * 0.30;
        let sr = (sw.min(sh) * 0.17).max(30.0);
        ffi::DrawCircleGradient(
            ffi::Vector2 { x: sx, y: sy },
            sr,
            color(255, 220, 80),
            color(255, 0, 180),
        );
        let mut yy = sy + sr * 0.05;
        let mut th = sr * 0.04;
        while yy < sy + sr {
            ffi::DrawRectangle(
                (sx - sr) as i32,
                yy as i32,
                (sr * 2.0) as i32,
                th as i32,
                color_a(24, 4, 48, 220),
            );
            yy += th + sr * 0.12;
            th *= 1.45;
        }
        // Perspective grid floor scrolling toward the viewer.
        let horizon = sh * 0.55;
        let phase = (now * 0.35).fract() as f32;
        for i in 1..=12 {
            let p = ((i as f32 + phase) / 13.0).powf(2.2);
            let y = horizon + (sh - horizon) * p;
            ffi::DrawRectangle(
                0,
                y as i32,
                sw as i32,
                1,
                color_a(0, 229, 255, (30.0 + 90.0 * p) as u8),
            );
        }
        for k in -10..=10 {
            ffi::DrawLine(
                (sw / 2.0 + k as f32 * 8.0) as i32,
                horizon as i32,
                (sw / 2.0 + k as f32 * 95.0) as i32,
                sh as i32,
                color_a(0, 229, 255, 55),
            );
        }
        // Ambient dust.
        for &(fx, fy, speed, size) in dust {
            let y = (fy * sh - now as f32 * speed * sh).rem_euclid(sh);
            ffi::DrawCircle((fx * sw) as i32, y as i32, size, color_a(0, 229, 255, 70));
        }
    }
}

fn draw_frame_and_scanlines(sw: f32, sh: f32) {
    unsafe {
        let c = color_a(0, 229, 255, 90);
        ffi::DrawRectangle(0, 0, sw as i32, 2, c);
        ffi::DrawRectangle(0, sh as i32 - 2, sw as i32, 2, c);
        ffi::DrawRectangle(0, 0, 2, sh as i32, c);
        ffi::DrawRectangle(sw as i32 - 2, 0, 2, sh as i32, c);
        let mut y = 0;
        while y < sh as i32 {
            ffi::DrawRectangle(0, y, sw as i32, 1, color_a(0, 0, 0, 14));
            y += 4;
        }
    }
}

fn main() {
    unsafe {
        ffi::SetTraceLogLevel(ffi::TraceLogLevel::LOG_ERROR as i32);
        if !cfg!(target_os = "linux") {
            let mut flags: u32 = 0;
            flags |= ffi::ConfigFlags::FLAG_WINDOW_RESIZABLE as u32;
            flags |= ffi::ConfigFlags::FLAG_WINDOW_HIGHDPI as u32;
            ffi::SetConfigFlags(flags);
        }
        // On Gizlet OS (Linux/DRM) 0,0 opens at the display's own size;
        // on desktop use a fixed window.
        let (w, h) = if cfg!(target_os = "linux") { (0, 0) } else { (800, 600) };
        let title = CString::new("Block Breaker").unwrap();
        ffi::InitWindow(w, h, title.as_ptr());
        if !ffi::IsWindowReady() {
            eprintln!("blockbreaker: the display could not be opened");
            std::process::exit(1);
        }
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(60);
    }

    let mut input = Input::default();
    let mut audio = Audio::new();
    let mut rng = Rng(0x9E3779B9);

    let mut score: u32 = 0;
    let mut lives: u32 = START_LIVES;
    let mut level: usize = 0;
    let (mut hp, mut max_hp, mut cols) = load_level(0);
    let mut paddle_x: f32 = 0.0;
    let mut balls: Vec<Ball> = Vec::new();
    let mut started = false;
    let mut game_over = false;
    let mut won = false;
    let mut level_clear_t: f32 = 0.0;
    let mut particles: Vec<Particle> = Vec::new();
    let mut popups: Vec<Popup> = Vec::new();
    let mut powerups: Vec<PowerUp> = Vec::new();
    let mut combo: u32 = 0;
    let mut ramp_mult: f32 = 1.0;
    let mut wide_t: f32 = 0.0;
    let mut slow_t: f32 = 0.0;
    let mut fire_t: f32 = 0.0;
    let mut shake_t: f32 = 0.0;
    let mut shake_mag: f32 = 0.0;
    let mut paddle_squash: f32 = 0.0;
    let mut last_size = (0, 0);
    let mut level_start: f64 = -1.0;
    let mut in_bonus = false;
    let mut pending_bonus = false;
    let mut pending_level: usize = 0;
    let mut level_banner_t: f32 = 1.2;
    // Ambient dust, generated once: (x fraction, y fraction, speed, size).
    let mut dust_rng = Rng(0xABCD_1234);
    let dust: Vec<(f32, f32, f32, f32)> = (0..36)
        .map(|_| {
            (
                dust_rng.next(),
                dust_rng.next(),
                0.02 + dust_rng.next() * 0.05,
                1.0 + dust_rng.next() * 2.0,
            )
        })
        .collect();

    while unsafe { !ffi::WindowShouldClose() } {
        let sw = unsafe { ffi::GetScreenWidth() as f32 };
        let sh = unsafe { ffi::GetScreenHeight() as f32 };
        let l = layout(sw, sh, cols);
        let base_speed = sw.max(sh) * 0.42 * (1.0 + 0.08 * level as f32);
        let dt = unsafe { ffi::GetFrameTime() }.clamp(0.0, 0.05);
        let now = unsafe { ffi::GetTime() };
        if level_start < 0.0 {
            level_start = now;
        }

        if (sw as i32, sh as i32) != last_size {
            last_size = (sw as i32, sh as i32);
            paddle_x = sw / 2.0;
            if balls.is_empty() {
                balls.push(serve_ball(sw, sh));
            }
        }

        let frame = input.read(now);

        // B toggles mute.
        if frame.active(Button::B) {
            audio.toggle_mute();
        }
        audio.tick();

        // Restart from game over / victory.
        if game_over && frame.active(Button::A) {
            score = 0;
            lives = START_LIVES;
            level = 0;
            let (h, m, c) = load_level(0);
            hp = h;
            max_hp = m;
            cols = c;
            game_over = false;
            won = false;
            started = false;
            combo = 0;
            ramp_mult = 1.0;
            wide_t = 0.0;
            slow_t = 0.0;
            fire_t = 0.0;
            paddle_x = sw / 2.0;
            balls = vec![serve_ball(sw, sh)];
            particles.clear();
            popups.clear();
            powerups.clear();
            level_start = now;
            in_bonus = false;
            pending_bonus = false;
            level_banner_t = 1.2;
        }

        if !started && !game_over && frame.active(Button::A) {
            started = true;
        }

        // Level-clear banner counts down, then advances.
        if level_clear_t > 0.0 {
            level_clear_t -= dt;
            if level_clear_t <= 0.0 {
                if pending_bonus {
                    let (h, m, c) = load_bonus();
                    hp = h;
                    max_hp = m;
                    cols = c;
                    in_bonus = true;
                } else {
                    level = pending_level;
                    let (h, m, c) = load_level(level);
                    hp = h;
                    max_hp = m;
                    cols = c;
                    in_bonus = false;
                }
                started = false;
                combo = 0;
                ramp_mult = 1.0;
                paddle_x = sw / 2.0;
                balls = vec![serve_ball(sw, sh)];
                powerups.clear();
                level_start = now;
                level_banner_t = 1.2;
            }
        }
        level_banner_t = (level_banner_t - dt).max(0.0);

        if !game_over && level_clear_t <= 0.0 {
            // Effect timers.
            wide_t = (wide_t - dt).max(0.0);
            slow_t = (slow_t - dt).max(0.0);
            fire_t = (fire_t - dt).max(0.0);
            paddle_squash = (paddle_squash - dt * 6.0).max(0.0);

            // Paddle movement.
            let paddle_speed = sw.max(sh) * 0.95;
            if frame.mapped.down(Button::Left) {
                paddle_x -= paddle_speed * dt;
            }
            if frame.mapped.down(Button::Right) {
                paddle_x += paddle_speed * dt;
            }
            let eff_pw = eff_paddle_w(l.paddle_w, wide_t);
            paddle_x = paddle_x.clamp(eff_pw / 2.0, sw - eff_pw / 2.0);

            // Power-ups fall.
            for p in powerups.iter_mut() {
                p.y += p.vy * dt;
            }
            let mut caught: Vec<PowerUp> = Vec::new();
            powerups.retain(|p| {
                if p.y - 17.0 <= l.paddle_y
                    && p.y + 17.0 >= l.paddle_y
                    && p.x >= paddle_x - eff_pw / 2.0
                    && p.x <= paddle_x + eff_pw / 2.0
                {
                    caught.push(PowerUp {
                        x: p.x,
                        y: p.y,
                        vy: p.vy,
                        kind: p.kind,
                    });
                    return false;
                }
                p.y < sh + 20.0
            });
            for p in caught {
                audio.powerup();
                match p.kind {
                    PowerKind::Wide => {
                        wide_t = 10.0;
                        popups.push(Popup {
                            x: paddle_x,
                            y: l.paddle_y - 30.0,
                            text: "WIDE!".into(),
                            life: 0.9,
                            r: 120,
                            g: 220,
                            b: 255,
                        });
                    }
                    PowerKind::Slow => {
                        slow_t = 8.0;
                        popups.push(Popup {
                            x: paddle_x,
                            y: l.paddle_y - 30.0,
                            text: "SLOW!".into(),
                            life: 0.9,
                            r: 120,
                            g: 255,
                            b: 200,
                        });
                    }
                    PowerKind::Fire => {
                        fire_t = 6.0;
                        popups.push(Popup {
                            x: paddle_x,
                            y: l.paddle_y - 30.0,
                            text: "FIRE!".into(),
                            life: 0.9,
                            r: 255,
                            g: 140,
                            b: 40,
                        });
                    }
                    PowerKind::Life => {
                        lives = (lives + 1).min(MAX_LIVES);
                        popups.push(Popup {
                            x: paddle_x,
                            y: l.paddle_y - 30.0,
                            text: "+1 LIFE".into(),
                            life: 0.9,
                            r: 255,
                            g: 120,
                            b: 120,
                        });
                    }
                    PowerKind::Multi => {
                        let snapshot: Vec<(f32, f32, f32, f32)> =
                            balls.iter().map(|b| (b.x, b.y, b.dx, b.dy)).collect();
                        for (bx, by, dx, dy) in snapshot {
                            for sign in [-1.0f32, 1.0] {
                                if balls.len() >= 5 {
                                    break;
                                }
                                let ang = sign * 0.436; // 25 degrees
                                let (s, c) = (ang.sin(), ang.cos());
                                balls.push(Ball {
                                    x: bx,
                                    y: by,
                                    dx: dx * c - dy * s,
                                    dy: dx * s + dy * c,
                                    trail: VecDeque::new(),
                                });
                            }
                        }
                        popups.push(Popup {
                            x: paddle_x,
                            y: l.paddle_y - 30.0,
                            text: "MULTI-BALL!".into(),
                            life: 0.9,
                            r: 255,
                            g: 220,
                            b: 120,
                        });
                    }
                }
            }

            if started {
                let eff_speed = base_speed * ramp_mult * if slow_t > 0.0 { 0.6 } else { 1.0 };
                let mut lost_all = false;
                let mut i = 0;
                while i < balls.len() {
                    let b = &mut balls[i];
                    b.trail.push_back((b.x, b.y));
                    if b.trail.len() > 8 {
                        b.trail.pop_front();
                    }
                    b.x += b.dx * eff_speed * dt;
                    b.y += b.dy * eff_speed * dt;

                    // Walls.
                    if b.x - l.ball_r <= 0.0 || b.x + l.ball_r >= sw {
                        b.dx = -b.dx;
                        b.x = b.x.clamp(l.ball_r, sw - l.ball_r);
                    }
                    if b.y - l.ball_r <= 0.0 {
                        b.dy = -b.dy;
                        b.y = l.ball_r;
                    }

                    // Paddle bounce with angle from hit offset.
                    if b.dy > 0.0
                        && b.y + l.ball_r >= l.paddle_y
                        && b.y - l.ball_r <= l.paddle_y + l.paddle_h
                        && b.x >= paddle_x - eff_pw / 2.0
                        && b.x <= paddle_x + eff_pw / 2.0
                    {
                        let offset = ((b.x - paddle_x) / (eff_pw / 2.0)).clamp(-1.0, 1.0);
                        let ang = offset * 1.0;
                        b.dx = ang.sin();
                        b.dy = -ang.cos();
                        b.y = l.paddle_y - l.ball_r;
                        combo = 0;
                        paddle_squash = 1.0;
                        audio.paddle();
                        shake_t = 0.08;
                        shake_mag = 1.5;
                        spawn_burst(
                            &mut particles,
                            &mut rng,
                            b.x,
                            l.paddle_y,
                            (255, 255, 255),
                            3,
                            90.0,
                        );
                    }

                    // Bricks: one per ball per frame.
                    'brick: for row in 0..hp.len() {
                        for col in 0..hp[row].len() {
                            if hp[row][col] == 0 {
                                continue;
                            }
                            let (bx, by, bw, bh) = brick_rect(&l, row, col);
                            if b.x + l.ball_r >= bx
                                && b.x - l.ball_r <= bx + bw
                                && b.y + l.ball_r >= by
                                && b.y - l.ball_r <= by + bh
                            {
                                let center_x = bx + bw / 2.0;
                                let center_y = by + bh / 2.0;
                                let rgb = brick_color(max_hp[row][col]);
                                // Steel bricks bounce the ball but never break.
                                if hp[row][col] == 9 {
                                    spawn_burst(
                                        &mut particles,
                                        &mut rng,
                                        center_x,
                                        center_y,
                                        (200, 210, 220),
                                        4,
                                        90.0,
                                    );
                                    if fire_t <= 0.0 {
                                        b.dy = -b.dy;
                                    }
                                    break 'brick;
                                }
                                let was_x = hp[row][col] == 4;
                                let was_b = hp[row][col] == 5;
                                if hp[row][col] <= 3 {
                                    hp[row][col] -= 1;
                                } else {
                                    hp[row][col] = 0; // X and B break in one hit
                                }
                                audio.brick();
                                if hp[row][col] == 0 {
                                    combo += 1;
                                    let gained = if was_b {
                                        30
                                    } else if was_x {
                                        20
                                    } else {
                                        10 * (1 + combo / 8)
                                    };
                                    score += gained;
                                    ramp_mult = (ramp_mult + 0.01).min(1.6);
                                    spawn_burst(
                                        &mut particles,
                                        &mut rng,
                                        center_x,
                                        center_y,
                                        rgb,
                                        16,
                                        220.0,
                                    );
                                    popups.push(Popup {
                                        x: center_x,
                                        y: center_y,
                                        text: format!("+{gained}"),
                                        life: 0.8,
                                        r: 255,
                                        g: 255,
                                        b: 255,
                                    });
                                    shake_t = 0.12;
                                    shake_mag = 3.0;
                                    if was_b || rng.next() < DROP_CHANCE {
                                        let kind = match rng.next() {
                                            r if r < 0.25 => PowerKind::Wide,
                                            r if r < 0.45 => PowerKind::Multi,
                                            r if r < 0.65 => PowerKind::Slow,
                                            r if r < 0.85 => PowerKind::Fire,
                                            _ => PowerKind::Life,
                                        };
                                        powerups.push(PowerUp {
                                            x: center_x,
                                            y: center_y,
                                            vy: sh * 0.28,
                                            kind,
                                        });
                                    }
                                    if was_x {
                                        // Chain explosion: damage neighbours,
                                        // chained X bricks explode too.
                                        shake_t = 0.2;
                                        shake_mag = 5.0;
                                        let mut queue: VecDeque<(usize, usize)> =
                                            VecDeque::new();
                                        for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                                            let nr = row as isize + dr;
                                            let nc = col as isize + dc;
                                            if nr >= 0
                                                && nc >= 0
                                                && (nr as usize) < hp.len()
                                                && (nc as usize) < hp[nr as usize].len()
                                                && hp[nr as usize][nc as usize] != 0
                                                && hp[nr as usize][nc as usize] != 9
                                            {
                                                queue.push_back((nr as usize, nc as usize));
                                            }
                                        }
                                        while let Some((nr, nc)) = queue.pop_front() {
                                            if hp[nr][nc] == 0 || hp[nr][nc] == 9 {
                                                continue;
                                            }
                                            let chain_x = hp[nr][nc] == 4;
                                            if hp[nr][nc] <= 3 {
                                                hp[nr][nc] -= 1;
                                            } else {
                                                hp[nr][nc] = 0;
                                            }
                                            let (c2x, c2y, c2w, c2h) =
                                                brick_rect(&l, nr, nc);
                                            spawn_burst(
                                                &mut particles,
                                                &mut rng,
                                                c2x + c2w / 2.0,
                                                c2y + c2h / 2.0,
                                                brick_color(max_hp[nr][nc]),
                                                10,
                                                180.0,
                                            );
                                            if hp[nr][nc] == 0 {
                                                combo += 1;
                                                score += if chain_x { 20 } else { 10 };
                                                if chain_x {
                                                    for (dr, dc) in
                                                        [(-1, 0), (1, 0), (0, -1), (0, 1)]
                                                    {
                                                        let nnr = nr as isize + dr;
                                                        let nnc = nc as isize + dc;
                                                        if nnr >= 0
                                                            && nnc >= 0
                                                            && (nnr as usize) < hp.len()
                                                            && (nnc as usize)
                                                                < hp[nnr as usize].len()
                                                            && hp[nnr as usize][nnc as usize]
                                                                != 0
                                                            && hp[nnr as usize][nnc as usize]
                                                                != 9
                                                        {
                                                            queue.push_back((
                                                                nnr as usize,
                                                                nnc as usize,
                                                            ));
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                } else {
                                    // Cracked, not destroyed: small burst.
                                    spawn_burst(
                                        &mut particles,
                                        &mut rng,
                                        center_x,
                                        center_y,
                                        rgb,
                                        6,
                                        120.0,
                                    );
                                    score += 5;
                                }
                                if fire_t <= 0.0 {
                                    b.dy = -b.dy;
                                }
                                break 'brick;
                            }
                        }
                    }

                    if b.y - l.ball_r > sh {
                        balls.remove(i);
                        lost_all = balls.is_empty();
                        continue;
                    }
                    i += 1;
                }

                if lost_all {
                    lives -= 1;
                    audio.life_lost();
                    shake_t = 0.25;
                    shake_mag = 6.0;
                    spawn_burst(
                        &mut particles,
                        &mut rng,
                        sw / 2.0,
                        sh - 10.0,
                        (255, 80, 80),
                        24,
                        260.0,
                    );
                    if lives == 0 {
                        game_over = true;
                        won = false;
                        audio.game_over();
                    } else {
                        started = false;
                        balls = vec![serve_ball(sw, sh)];
                        powerups.clear();
                    }
                }

                // Level cleared? (steel bricks never block completion)
                if !hp.iter().flatten().any(|&v| (1..=5).contains(&v)) {
                    if !in_bonus && level + 1 >= LEVELS.len() {
                        game_over = true;
                        won = true;
                        audio.win();
                    } else {
                        pending_level = level + 1;
                        pending_bonus = !in_bonus && (level + 1) % 2 == 0;
                        level_clear_t = 1.5;
                        audio.level_clear();
                        balls.clear();
                        powerups.clear();
                    }
                }
            }
        }

        // Particles and popups always animate.
        for p in particles.iter_mut() {
            p.vy += 900.0 * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        particles.retain(|p| p.life > 0.0);
        for p in popups.iter_mut() {
            p.y -= 40.0 * dt;
            p.life -= dt;
        }
        popups.retain(|p| p.life > 0.0);
        shake_t = (shake_t - dt).max(0.0);

        // Screen shake offset.
        let (ox, oy) = if shake_t > 0.0 {
            let m = shake_mag * (shake_t / 0.25).min(1.0);
            (
                (rng.next() * 2.0 - 1.0) * m,
                (rng.next() * 2.0 - 1.0) * m,
            )
        } else {
            (0.0, 0.0)
        };

        unsafe {
            ffi::BeginDrawing();
            draw_background(sw, sh, now, &dust);

            // Bricks with glow, spawn-in animation and breathing pulse.
            for row in 0..hp.len() {
                for col in 0..hp[row].len() {
                    if hp[row][col] == 0 {
                        continue;
                    }
                    let (bx, by, bw, bh) = brick_rect(&l, row, col);
                    let spawn_t = ((now - level_start - row as f64 * 0.06) / 0.25)
                        .clamp(0.0, 1.0) as f32;
                    let pulse = 0.85
                        + 0.15 * (now as f32 * 3.0 + row as f32 * 0.5 + col as f32 * 0.3).sin();
                    let rgb = brick_color(max_hp[row][col]);
                    let scale = 0.6 + 0.4 * spawn_t;
                    let w2 = bw * scale;
                    let h2 = bh * scale;
                    let cx = bx + bw / 2.0 - w2 / 2.0;
                    let cy = by + bh / 2.0 - h2 / 2.0;
                    glow_rect(cx + ox, cy + oy, w2, h2, rgb, 5.0, 35);
                    glow_rect(cx + ox, cy + oy, w2, h2, rgb, 2.0, 70);
                    ffi::DrawRectangle(
                        (cx + ox) as i32,
                        (cy + oy) as i32,
                        w2 as i32,
                        h2 as i32,
                        color_a(
                            (rgb.0 as f32 * pulse) as u8,
                            (rgb.1 as f32 * pulse) as u8,
                            (rgb.2 as f32 * pulse) as u8,
                            (255.0 * spawn_t) as u8,
                        ),
                    );
                    // Glass top highlight.
                    ffi::DrawRectangle(
                        (cx + ox) as i32,
                        (cy + oy) as i32,
                        w2 as i32,
                        2,
                        color_a(255, 255, 255, (180.0 * spawn_t) as u8),
                    );
                    // Crack lines when damaged.
                    if hp[row][col] < max_hp[row][col] {
                        ffi::DrawLine(
                            (cx + ox) as i32,
                            (cy + oy) as i32,
                            (cx + w2 * 0.5 + ox) as i32,
                            (cy + h2 * 0.5 + oy) as i32,
                            color(20, 20, 20),
                        );
                        ffi::DrawLine(
                            (cx + w2 * 0.5 + ox) as i32,
                            (cy + h2 * 0.5 + oy) as i32,
                            (cx + w2 + ox) as i32,
                            (cy + h2 + oy) as i32,
                            color(20, 20, 20),
                        );
                    }
                }
            }

            // Power-ups, pulsing with a glow halo.
            for p in &powerups {
                let (label, rgb) = match p.kind {
                    PowerKind::Wide => ("W", (120, 220, 255)),
                    PowerKind::Multi => ("x3", (255, 220, 120)),
                    PowerKind::Slow => ("S", (120, 255, 200)),
                    PowerKind::Fire => ("F", (255, 140, 40)),
                    PowerKind::Life => ("+", (255, 120, 120)),
                };
                let half = 17.0 * (1.0 + 0.08 * (now as f32 * 6.0).sin());
                glow_rect(p.x + ox, p.y + oy, half * 2.0, half * 2.0, rgb, 5.0, 40);
                ffi::DrawRectangle(
                    (p.x - half - 2.0 + ox) as i32,
                    (p.y - half - 2.0 + oy) as i32,
                    (half * 2.0 + 4.0) as i32,
                    (half * 2.0 + 4.0) as i32,
                    color(10, 10, 16),
                );
                ffi::DrawRectangle(
                    (p.x - half + ox) as i32,
                    (p.y - half + oy) as i32,
                    (half * 2.0) as i32,
                    (half * 2.0) as i32,
                    color(rgb.0, rgb.1, rgb.2),
                );
                let tw = text_width(label, 20);
                draw_text(
                    label,
                    (p.x - tw as f32 / 2.0 + ox) as i32,
                    (p.y - 12.0 + oy) as i32,
                    20,
                    color(10, 10, 16),
                );
            }

            // Paddle with glow and a travelling energy segment.
            let sq_w = eff_paddle_w(l.paddle_w, wide_t) * (1.0 + 0.15 * paddle_squash);
            let sq_h = l.paddle_h * (1.0 - 0.35 * paddle_squash);
            glow_rect(paddle_x - sq_w / 2.0 + ox, l.paddle_y + oy, sq_w, sq_h, (0, 229, 255), 6.0, 45);
            glow_rect(paddle_x - sq_w / 2.0 + ox, l.paddle_y + oy, sq_w, sq_h, (0, 229, 255), 3.0, 90);
            ffi::DrawRectangle(
                (paddle_x - sq_w / 2.0 + ox) as i32,
                (l.paddle_y + oy) as i32,
                sq_w as i32,
                sq_h as i32,
                color(220, 250, 255),
            );
            let seg = (now as f32 * 160.0).rem_euclid(sq_w + 60.0) - 30.0;
            ffi::DrawRectangle(
                (paddle_x - sq_w / 2.0 + seg + ox) as i32,
                (l.paddle_y + oy) as i32,
                26,
                sq_h as i32,
                color_a(255, 255, 255, 220),
            );
            ffi::DrawRectangle(
                (paddle_x - sq_w / 2.0 + ox) as i32,
                (l.paddle_y + sq_h + oy) as i32,
                sq_w as i32,
                3,
                color_a(255, 0, 160, 120),
            );

            // Balls with glow layers and a magenta->cyan gradient trail.
            for b in &balls {
                for (ti, (tx, ty)) in b.trail.iter().enumerate() {
                    let fade = (ti + 1) as f32 / b.trail.len().max(1) as f32;
                    let (r, g, bl) = if fire_t > 0.0 {
                        (255, 120, 40)
                    } else {
                        (
                            (255.0 * (1.0 - fade)) as u8,
                            (229.0 * fade) as u8,
                            (200.0 * (1.0 - fade) + 255.0 * fade) as u8,
                        )
                    };
                    ffi::DrawCircle(
                        (tx + ox) as i32,
                        (ty + oy) as i32,
                        l.ball_r * fade * 0.8,
                        color_a(r, g, bl, (90.0 * fade) as u8),
                    );
                }
                let (r, g, bl) = if fire_t > 0.0 {
                    (255, 90, 30)
                } else {
                    (0, 229, 255)
                };
                ffi::DrawCircle((b.x + ox) as i32, (b.y + oy) as i32, l.ball_r * 2.4, color_a(r, g, bl, 35));
                ffi::DrawCircle((b.x + ox) as i32, (b.y + oy) as i32, l.ball_r * 1.6, color_a(r, g, bl, 70));
                ffi::DrawCircle((b.x + ox) as i32, (b.y + oy) as i32, l.ball_r, color(255, 255, 255));
            }

            // Particles.
            for p in &particles {
                let fade = (p.life / p.max_life).clamp(0.0, 1.0);
                ffi::DrawCircle(
                    (p.x + ox) as i32,
                    (p.y + oy) as i32,
                    p.size * fade,
                    color_a(p.r, p.g, p.b, (255.0 * fade) as u8),
                );
            }

            // Floating score popups.
            for p in &popups {
                let fade = (p.life / 0.8).clamp(0.0, 1.0);
                draw_text(
                    &p.text,
                    (p.x + ox) as i32 - text_width(&p.text, 18) / 2,
                    (p.y + oy) as i32,
                    18,
                    color_a(p.r, p.g, p.b, (255.0 * fade) as u8),
                );
            }

            // HUD (neon).
            neon_text(&format!("Score: {score}"), 12 + ox as i32, 12 + oy as i32, 20, (0, 229, 255));
            neon_text(&format!("Lives: {lives}"), 12 + ox as i32, 38 + oy as i32, 20, (255, 0, 200));
            let lv_text = if in_bonus {
                "BONUS".to_string()
            } else {
                format!("LV{} {}", level + 1, LEVELS[level].0)
            };
            neon_text(
                &lv_text,
                12 + ox as i32,
                64 + oy as i32,
                20,
                (120, 220, 255),
            );
            if combo >= 3 {
                neon_text(
                    &format!("COMBO x{combo}"),
                    sw as i32 - text_width(&format!("COMBO x{combo}"), 24) - 12,
                    12 + oy as i32,
                    24,
                    (255, 140, 0),
                );
            }
            // Active effect timers.
            let mut ey = 64;
            if wide_t > 0.0 {
                neon_text(&format!("WIDE {:.0}s", wide_t), sw as i32 - 110, ey + oy as i32, 18, (120, 220, 255));
                ey += 24;
            }
            if slow_t > 0.0 {
                neon_text(&format!("SLOW {:.0}s", slow_t), sw as i32 - 110, ey + oy as i32, 18, (120, 255, 200));
                ey += 24;
            }
            if fire_t > 0.0 {
                neon_text(&format!("FIRE {:.0}s", fire_t), sw as i32 - 110, ey + oy as i32, 18, (255, 140, 40));
            }

            if level_clear_t > 0.0 {
                let msg = if pending_bonus { "BONUS ROUND!" } else { "LEVEL CLEARED!" };
                neon_text(
                    msg,
                    (sw as i32 - text_width(msg, 40)) / 2,
                    (sh as i32) / 2 - 20,
                    40,
                    (0, 255, 160),
                );
            } else if level_banner_t > 0.0 {
                let msg = if in_bonus {
                    "BONUS ROUND!".to_string()
                } else {
                    format!("LEVEL {} - {}", level + 1, LEVELS[level].0)
                };
                neon_text(
                    &msg,
                    (sw as i32 - text_width(&msg, 32)) / 2,
                    (sh as i32) / 2 - 16,
                    32,
                    (0, 229, 255),
                );
            } else if game_over {
                let msg = if won { "YOU WIN!" } else { "GAME OVER" };
                neon_text(
                    msg,
                    (sw as i32 - text_width(msg, 40)) / 2,
                    (sh as i32) / 2 - 40,
                    40,
                    if won { (0, 255, 160) } else { (255, 60, 60) },
                );
                neon_text(
                    &format!("Final score: {score}"),
                    (sw as i32 - text_width(&format!("Final score: {score}"), 22)) / 2,
                    (sh as i32) / 2,
                    22,
                    (220, 250, 255),
                );
                let hint = "Press A to play again";
                neon_text(
                    hint,
                    (sw as i32 - text_width(hint, 20)) / 2,
                    (sh as i32) / 2 + 32,
                    20,
                    (220, 250, 255),
                );
            } else if !started {
                let hint = "Press A to serve";
                neon_text(
                    hint,
                    (sw as i32 - text_width(hint, 20)) / 2,
                    (sh as i32) / 2,
                    20,
                    (220, 250, 255),
                );
            }
            draw_frame_and_scanlines(sw, sh);
            ffi::EndDrawing();
        }
    }

    audio.close();
    unsafe { ffi::CloseWindow() };
}
