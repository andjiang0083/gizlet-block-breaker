use raylib::prelude::*;

const BRICK_ROWS: i32 = 5;
const BRICK_COLS: i32 = 10;
const BRICK_WIDTH: i32 = 60;
const BRICK_HEIGHT: i32 = 20;
const PADDLE_WIDTH: i32 = 100;
const PADDLE_HEIGHT: i32 = 15;
const BALL_RADIUS: i32 = 8;

#[derive(Clone, Copy)]
struct Brick {
    x: i32,
    y: i32,
    hit: bool,
}

#[derive(Clone, Copy)]
struct Ball {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

fn main() {
    let (mut rl, thread) = raylib::init().size(0, 0).title("Block Breaker").build();

    let mut paddle_x = 400.0;
    let mut ball = Ball {
        x: 400.0,
        y: 300.0,
        vx: 5.0,
        vy: -5.0,
    };
    let mut bricks: Vec<Brick> = Vec::new();
    let mut score = 0;
    let mut game_over = false;

    // Initialize bricks
    let start_x = 100;
    let start_y = 50;
    for row in 0..BRICK_ROWS {
        for col in 0..BRICK_COLS {
            bricks.push(Brick {
                x: start_x + col * (BRICK_WIDTH + 5),
                y: start_y + row * (BRICK_HEIGHT + 5),
                hit: false,
            });
        }
    }

    while !rl.window_should_close() {
        let screen_width = rl.get_screen_width();
        let screen_height = rl.get_screen_height();

        // Update paddle position
        if rl.is_key_down(KeyboardKey::KEY_LEFT) || rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_LEFT_FACE_LEFT) {
            paddle_x -= 8.0;
        }
        if rl.is_key_down(KeyboardKey::KEY_RIGHT) || rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_RIGHT_FACE_RIGHT) {
            paddle_x += 8.0;
        }

        // Clamp paddle
        if paddle_x < PADDLE_WIDTH as f32 / 2.0 {
            paddle_x = PADDLE_WIDTH as f32 / 2.0;
        }
        if paddle_x > screen_width as f32 - PADDLE_WIDTH as f32 / 2.0 {
            paddle_x = screen_width as f32 - PADDLE_WIDTH as f32 / 2.0;
        }

        if !game_over {
            // Update ball
            ball.x += ball.vx;
            ball.y += ball.vy;

            // Ball collision with walls
            if ball.x - BALL_RADIUS as f32 <= 0.0 || ball.x + BALL_RADIUS as f32 >= screen_width as f32 {
                ball.vx = -ball.vx;
            }
            if ball.y - BALL_RADIUS as f32 <= 0.0 {
                ball.vy = -ball.vy;
            }

            // Ball collision with paddle
            let paddle_y = screen_height as f32 - 50.0;
            if ball.y + BALL_RADIUS as f32 >= paddle_y
                && ball.y + BALL_RADIUS as f32 <= paddle_y + PADDLE_HEIGHT as f32
                && ball.x >= paddle_x - PADDLE_WIDTH as f32 / 2.0
                && ball.x <= paddle_x + PADDLE_WIDTH as f32 / 2.0
            {
                ball.vy = -ball.vy;
            }

            // Ball collision with bricks
            for brick in bricks.iter_mut() {
                if !brick.hit
                    && ball.x + BALL_RADIUS as f32 >= brick.x as f32
                    && ball.x - BALL_RADIUS as f32 <= (brick.x + BRICK_WIDTH) as f32
                    && ball.y + BALL_RADIUS as f32 >= brick.y as f32
                    && ball.y - BALL_RADIUS as f32 <= (brick.y + BRICK_HEIGHT) as f32
                {
                    brick.hit = true;
                    ball.vy = -ball.vy;
                    score += 10;
                }
            }

            // Ball falls below screen
            if ball.y - BALL_RADIUS as f32 > screen_height as f32 {
                game_over = true;
            }

            // Check win condition
            if bricks.iter().all(|b| b.hit) {
                game_over = true;
            }
        }

        // Draw
        let mut d = rl.begin_drawing(&thread);
        d.clear_background(Color::BLACK);

        // Draw bricks
        for brick in bricks.iter() {
            if !brick.hit {
                d.draw_rectangle(
                    brick.x,
                    brick.y,
                    BRICK_WIDTH,
                    BRICK_HEIGHT,
                    Color::new(100, 150, 255, 255),
                );
            }
        }

        // Draw paddle
        d.draw_rectangle(
            (paddle_x - PADDLE_WIDTH as f32 / 2.0) as i32,
            (screen_height - 50) as i32,
            PADDLE_WIDTH,
            PADDLE_HEIGHT,
            Color::new(255, 255, 255, 255),
        );

        // Draw ball
        d.draw_circle(
            ball.x as i32,
            ball.y as i32,
            BALL_RADIUS as f32,
            Color::new(255, 200, 50, 255),
        );

        // Draw score
        d.draw_text(
            &format!("Score: {}", score),
            10,
            10,
            20,
            Color::WHITE,
        );

        if game_over {
            let msg = if bricks.iter().all(|b| b.hit) { "YOU WIN!" } else { "GAME OVER" };
            let text_width = d.measure_text(msg, 40);
            d.draw_text(
                msg,
                (screen_width - text_width) / 2,
                screen_height / 2,
                40,
                Color::new(255, 100, 100, 255),
            );
        }
    }
}
