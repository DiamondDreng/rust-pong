use bevy::prelude::*;

// Playfield size. Matches Bevy's default 1280x720 window.
const ARENA: Vec2 = Vec2::new(1280.0, 720.0);

const PADDLE_SIZE: Vec2 = Vec2::new(20.0, 120.0);
const PADDLE_MARGIN: f32 = 40.0; // distance from the screen edge
const PADDLE_SPEED: f32 = 500.0;

const BALL_SIZE: f32 = 20.0;
const BALL_START_SPEED: f32 = 400.0;
const BALL_MAX_SPEED: f32 = 1000.0;
const BALL_SPEEDUP: f32 = 1.05; // speed multiplier on each paddle hit
const MAX_BOUNCE_ANGLE: f32 = 1.0; // radians, roughly 57 degrees

// ---------- Components & resources ----------

/// A paddle, and the keys that move it.
#[derive(Component)]
struct Paddle {
    up: KeyCode,
    down: KeyCode,
}

#[derive(Component)]
struct Ball;

#[derive(Component)]
struct Velocity(Vec2);

#[derive(Resource, Default)]
struct Score {
    left: u32,
    right: u32,
}

// ---------- App ----------

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Pong  |  0 : 0".into(),
                resizable: false,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.04, 0.04, 0.07)))
        .init_resource::<Score>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (move_paddles, move_ball, ball_collisions, check_goals).chain(),
        )
        .run();
}

// ---------- Systems ----------

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);

    // Paddles
    let paddle_x = ARENA.x / 2.0 - PADDLE_MARGIN;
    commands.spawn((
        Paddle {
            up: KeyCode::KeyW,
            down: KeyCode::KeyS,
        },
        Sprite::from_color(Color::WHITE, PADDLE_SIZE),
        Transform::from_xyz(-paddle_x, 0.0, 0.0),
    ));
    commands.spawn((
        Paddle {
            up: KeyCode::ArrowUp,
            down: KeyCode::ArrowDown,
        },
        Sprite::from_color(Color::WHITE, PADDLE_SIZE),
        Transform::from_xyz(paddle_x, 0.0, 0.0),
    ));

    // Ball
    commands.spawn((
        Ball,
        Velocity(serve(1.0, 0)),
        Sprite::from_color(Color::WHITE, Vec2::splat(BALL_SIZE)),
        Transform::from_xyz(0.0, 0.0, 1.0),
    ));

    // Dashed center line (purely decoration)
    let dash = Vec2::new(6.0, 24.0);
    let step = 48.0;
    let count = (ARENA.y / step) as i32;
    for i in 0..count {
        let y = -ARENA.y / 2.0 + step / 2.0 + i as f32 * step;
        commands.spawn((
            Sprite::from_color(Color::srgb(0.25, 0.25, 0.3), dash),
            Transform::from_xyz(0.0, y, -1.0),
        ));
    }
}

fn move_paddles(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut paddles: Query<(&mut Transform, &Paddle)>,
) {
    let limit = ARENA.y / 2.0 - PADDLE_SIZE.y / 2.0;

    for (mut transform, paddle) in &mut paddles {
        let mut direction = 0.0;
        if keys.pressed(paddle.up) {
            direction += 1.0;
        }
        if keys.pressed(paddle.down) {
            direction -= 1.0;
        }

        let new_y = transform.translation.y + direction * PADDLE_SPEED * time.delta_secs();
        transform.translation.y = new_y.clamp(-limit, limit);
    }
}

fn move_ball(time: Res<Time>, ball: Single<(&mut Transform, &Velocity), With<Ball>>) {
    let (mut transform, velocity) = ball.into_inner();
    transform.translation += (velocity.0 * time.delta_secs()).extend(0.0);
}

fn ball_collisions(
    ball: Single<(&mut Transform, &mut Velocity), With<Ball>>,
    paddles: Query<&Transform, (With<Paddle>, Without<Ball>)>,
) {
    let (mut ball_tf, mut velocity) = ball.into_inner();

    // Bounce off the top and bottom walls
    let wall_limit = ARENA.y / 2.0 - BALL_SIZE / 2.0;
    if ball_tf.translation.y > wall_limit && velocity.0.y > 0.0 {
        ball_tf.translation.y = wall_limit;
        velocity.0.y = -velocity.0.y;
    } else if ball_tf.translation.y < -wall_limit && velocity.0.y < 0.0 {
        ball_tf.translation.y = -wall_limit;
        velocity.0.y = -velocity.0.y;
    }

    // Bounce off paddles (simple box-vs-box overlap test)
    for paddle_tf in &paddles {
        let delta = ball_tf.translation.truncate() - paddle_tf.translation.truncate();

        let overlap_x = delta.x.abs() < (PADDLE_SIZE.x + BALL_SIZE) / 2.0;
        let overlap_y = delta.y.abs() < (PADDLE_SIZE.y + BALL_SIZE) / 2.0;
        let moving_toward_paddle = velocity.0.x * delta.x < 0.0;

        if overlap_x && overlap_y && moving_toward_paddle {
            // Send the ball away from the paddle, angled by where it hit:
            // center = straight, top/bottom edge = steep.
            let dir_x = delta.x.signum();
            let offset = (delta.y / (PADDLE_SIZE.y / 2.0)).clamp(-1.0, 1.0);
            let angle = offset * MAX_BOUNCE_ANGLE;
            let speed = (velocity.0.length() * BALL_SPEEDUP).min(BALL_MAX_SPEED);

            velocity.0 = Vec2::new(dir_x * angle.cos(), angle.sin()) * speed;
            // Push the ball out of the paddle so it can't hit twice
            ball_tf.translation.x =
                paddle_tf.translation.x + dir_x * (PADDLE_SIZE.x + BALL_SIZE) / 2.0;
            break;
        }
    }
}

fn check_goals(
    ball: Single<(&mut Transform, &mut Velocity), With<Ball>>,
    mut score: ResMut<Score>,
    mut window: Single<&mut Window>,
) {
    let (mut transform, mut velocity) = ball.into_inner();

    let out_of_bounds = ARENA.x / 2.0 + BALL_SIZE;
    let x = transform.translation.x;

    // The next serve goes toward the player who just conceded.
    let direction = if x < -out_of_bounds {
        score.right += 1;
        -1.0
    } else if x > out_of_bounds {
        score.left += 1;
        1.0
    } else {
        return;
    };

    transform.translation = Vec3::new(0.0, 0.0, 1.0);
    velocity.0 = serve(direction, score.left + score.right);
    window.title = format!("Pong  |  {} : {}", score.left, score.right);
}

/// Starting velocity for a serve. `direction` is -1.0 (left) or 1.0 (right);
/// `turn` alternates the vertical angle so serves aren't identical.
fn serve(direction: f32, turn: u32) -> Vec2 {
    let y = if turn % 2 == 0 { 0.4 } else { -0.4 };
    Vec2::new(direction, y).normalize() * BALL_START_SPEED
}
