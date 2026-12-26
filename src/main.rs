use std::ffi::CString;

use gizlet_device_input::{Button, Input};
use raylib_sys as ffi;

const ROWS: usize = 5;
const COLS: usize = 10;
const START_LIVES: u32 = 3;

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

fn layout(sw: f32, sh: f32) -> Layout {
    let margin = (sw * 0.03).clamp(10.0, 24.0);
    let gap = (sw * 0.006).clamp(3.0, 6.0);
    let brick_w = (sw - 2.0 * margin - (COLS as f32 - 1.0) * gap) / COLS as f32;
    let brick_h = (brick_w * 0.38).clamp(12.0, 30.0);
    let top = (sh * 0.12).clamp(36.0, 90.0);
    let paddle_w = (sw * 0.16).clamp(56.0, 150.0);
    Layout {
        brick_w,
        brick_h,
        gap,
        margin,
        top,
        paddle_w,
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

fn serve(sw: f32, sh: f32, speed: f32) -> (f32, f32, f32, f32) {
    // Ball starts centered, moving up at a slight angle.
    let dir = 0.35f32;
    let len = (1.0 + dir * dir).sqrt();
    (sw / 2.0, sh * 0.62, speed * dir / len, -speed / len)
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
    let mut score: u32 = 0;
    let mut lives: u32 = START_LIVES;
    let mut hits = vec![false; ROWS * COLS];
    let mut paddle_x: f32 = 0.0;
    let mut ball = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut started = false;
    let mut game_over = false;
    let mut won = false;
    let mut last_size = (0, 0);

    while unsafe { !ffi::WindowShouldClose() } {
        let sw = unsafe { ffi::GetScreenWidth() as f32 };
        let sh = unsafe { ffi::GetScreenHeight() as f32 };
        let l = layout(sw, sh);
        let speed = sw.max(sh) * 0.42;
        let dt = unsafe { ffi::GetFrameTime() }.clamp(0.0, 0.05);

        if (sw as i32, sh as i32) != last_size {
            last_size = (sw as i32, sh as i32);
            paddle_x = sw / 2.0;
            if !started {
                ball = serve(sw, sh, speed);
            }
        }

        let frame = input.read(unsafe { ffi::GetTime() });

        if game_over && frame.active(Button::A) {
            score = 0;
            lives = START_LIVES;
            hits = vec![false; ROWS * COLS];
            game_over = false;
            won = false;
            started = false;
            paddle_x = sw / 2.0;
            ball = serve(sw, sh, speed);
        }

        if !started && frame.active(Button::A) {
            started = true;
        }

        if !game_over {
            // Paddle movement.
            let paddle_speed = sw.max(sh) * 0.95;
            if frame.mapped.down(Button::Left) {
                paddle_x -= paddle_speed * dt;
            }
            if frame.mapped.down(Button::Right) {
                paddle_x += paddle_speed * dt;
            }
            paddle_x = paddle_x.clamp(l.paddle_w / 2.0, sw - l.paddle_w / 2.0);

            if started {
                ball.0 += ball.2 * dt;
                ball.1 += ball.3 * dt;

                // Walls.
                if ball.0 - l.ball_r <= 0.0 || ball.0 + l.ball_r >= sw {
                    ball.2 = -ball.2;
                    ball.0 = ball.0.clamp(l.ball_r, sw - l.ball_r);
                }
                if ball.1 - l.ball_r <= 0.0 {
                    ball.3 = -ball.3;
                    ball.1 = l.ball_r;
                }

                // Paddle: bounce with angle from hit offset.
                if ball.3 > 0.0
                    && ball.1 + l.ball_r >= l.paddle_y
                    && ball.1 - l.ball_r <= l.paddle_y + l.paddle_h
                    && ball.0 >= paddle_x - l.paddle_w / 2.0
                    && ball.0 <= paddle_x + l.paddle_w / 2.0
                {
                    let offset = ((ball.0 - paddle_x) / (l.paddle_w / 2.0)).clamp(-1.0, 1.0);
                    let ang = offset * 1.0; // up to ~57 degrees
                    let len = (1.0 + ang * ang).sqrt();
                    ball.2 = speed * ang / len;
                    ball.3 = -speed / len;
                    ball.1 = l.paddle_y - l.ball_r;
                }

                // Bricks: circle vs rect, expanded by the ball radius.
                for row in 0..ROWS {
                    for col in 0..COLS {
                        let idx = row * COLS + col;
                        if hits[idx] {
                            continue;
                        }
                        let (bx, by, bw, bh) = brick_rect(&l, row, col);
                        if ball.0 + l.ball_r >= bx
                            && ball.0 - l.ball_r <= bx + bw
                            && ball.1 + l.ball_r >= by
                            && ball.1 - l.ball_r <= by + bh
                        {
                            hits[idx] = true;
                            score += 10;
                            ball.3 = -ball.3;
                        }
                    }
                }

                // Ball lost.
                if ball.1 - l.ball_r > sh {
                    lives -= 1;
                    if lives == 0 {
                        game_over = true;
                        won = false;
                    } else {
                        started = false;
                        ball = serve(sw, sh, speed);
                    }
                }

                if hits.iter().all(|&h| h) {
                    game_over = true;
                    won = true;
                }
            }
        }

        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(color(10, 12, 20));

            // Bricks, brighter on upper rows.
            for row in 0..ROWS {
                for col in 0..COLS {
                    if hits[row * COLS + col] {
                        continue;
                    }
                    let (bx, by, bw, bh) = brick_rect(&l, row, col);
                    let shade = (90 + (ROWS - row) * 28).min(255) as u8;
                    ffi::DrawRectangle(bx as i32, by as i32, bw as i32, bh as i32, color(70, shade, 255));
                }
            }

            ffi::DrawRectangle(
                (paddle_x - l.paddle_w / 2.0) as i32,
                l.paddle_y as i32,
                l.paddle_w as i32,
                l.paddle_h as i32,
                color(255, 255, 255),
            );
            ffi::DrawCircle(ball.0 as i32, ball.1 as i32, l.ball_r, color(255, 200, 50));

            draw_text(&format!("Score: {score}"), 12, 12, 20, color(255, 255, 255));
            draw_text(&format!("Lives: {lives}"), 12, 38, 20, color(255, 255, 255));

            if game_over {
                let msg = if won { "YOU WIN!" } else { "GAME OVER" };
                let size = 40;
                let w = text_width(msg, size);
                draw_text(msg, (sw as i32 - w) / 2, (sh as i32) / 2 - 40, size, color(255, 100, 100));
                let hint = "Press A to play again";
                let hw = text_width(hint, 20);
                draw_text(hint, (sw as i32 - hw) / 2, (sh as i32) / 2, 20, color(255, 255, 255));
            } else if !started {
                let hint = "Press A to serve";
                let hw = text_width(hint, 20);
                draw_text(hint, (sw as i32 - hw) / 2, (sh as i32) / 2, 20, color(255, 255, 255));
            }
            ffi::EndDrawing();
        }
    }

    unsafe { ffi::CloseWindow() };
}
