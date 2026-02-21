use macroquad::prelude::*;

const MAX_STEPS: usize = 7;
const ANIMATION_DURATION: f64 = 1.2; // seconds per step
const POINT_RADIUS: f32 = 6.0;
const LINE_THICKNESS: f32 = 2.0;
const CURVE_THICKNESS: f32 = 2.5;

// Colors
const BG_COLOR: Color = Color::new(0.05, 0.05, 0.10, 1.0);
const CONTROL_POINT_COLOR: Color = Color::new(0.95, 0.85, 0.30, 1.0);
const CONTROL_LINE_COLOR: Color = Color::new(0.95, 0.85, 0.30, 0.35);
const CURVE_COLOR: Color = Color::new(0.25, 0.75, 0.95, 1.0);
const DRAG_HIGHLIGHT_COLOR: Color = Color::new(1.0, 0.5, 0.2, 1.0);
const TEXT_COLOR: Color = Color::new(0.7, 0.7, 0.8, 1.0);

#[derive(PartialEq)]
enum AppState {
    Drawing,
    Animating,
}

/// Apply one step of Chaikin's algorithm.
/// For each pair of consecutive points, produce two new points:
///   Q = 3/4 * P0 + 1/4 * P1
///   R = 1/4 * P0 + 3/4 * P1
fn chaikin_step(points: &[Vec2]) -> Vec<Vec2> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let mut result = Vec::new();
    // Keep first point so the curve starts at the first control point
    result.push(points[0]);
    for i in 0..points.len() - 1 {
        let p0 = points[i];
        let p1 = points[i + 1];
        let q = p0 * 0.75 + p1 * 0.25;
        let r = p0 * 0.25 + p1 * 0.75;
        result.push(q);
        result.push(r);
    }
    // Keep last point so the curve ends at the last control point
    result.push(*points.last().unwrap());
    result
}

/// Precompute all steps from the control points.
fn compute_steps(control_points: &[Vec2]) -> Vec<Vec<Vec2>> {
    let mut steps = Vec::new();
    let mut current = control_points.to_vec();
    for _ in 0..MAX_STEPS {
        current = chaikin_step(&current);
        steps.push(current.clone());
    }
    steps
}

fn draw_polyline(points: &[Vec2], color: Color, thickness: f32) {
    if points.len() < 2 {
        return;
    }
    for i in 0..points.len() - 1 {
        draw_line(
            points[i].x,
            points[i].y,
            points[i + 1].x,
            points[i + 1].y,
            thickness,
            color,
        );
    }
}

fn draw_control_points(control_points: &[Vec2], drag_idx: Option<usize>) {
    // Draw connecting lines first
    draw_polyline(control_points, CONTROL_LINE_COLOR, LINE_THICKNESS);

    // Draw circles for each control point
    for (i, &pt) in control_points.iter().enumerate() {
        let color = if drag_idx == Some(i) {
            DRAG_HIGHLIGHT_COLOR
        } else {
            CONTROL_POINT_COLOR
        };
        // Outer ring
        draw_circle_lines(pt.x, pt.y, POINT_RADIUS + 2.0, 1.5, color);
        // Inner filled dot
        draw_circle(pt.x, pt.y, POINT_RADIUS * 0.45, color);
    }
}

fn find_nearest_point(points: &[Vec2], pos: Vec2, max_dist: f32) -> Option<usize> {
    points
        .iter()
        .enumerate()
        .filter_map(|(i, &p)| {
            let d = p.distance(pos);
            if d < max_dist { Some((i, d)) } else { None }
        })
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .map(|(i, _)| i)
}

fn draw_hud(state: &AppState, step: usize, control_count: usize) {
    let w = screen_width();
    let h = screen_height();

    // Title
    draw_text("CHAIKIN'S ALGORITHM", 20.0, 30.0, 22.0, Color::new(0.9, 0.9, 1.0, 0.9));

    // Instructions panel at bottom
    let panel_y = h - 80.0;
    draw_rectangle(0.0, panel_y, w, 80.0, Color::new(0.0, 0.0, 0.0, 0.5));

    match state {
        AppState::Drawing => {
            let msg1 = "LEFT CLICK — place control points   |   ENTER — start animation   |   ESC — quit   |   C — clear ";
            draw_text(msg1, 20.0, panel_y + 28.0, 16.0, TEXT_COLOR);
            let msg2 = "Drag existing points to move them";
            draw_text(msg2, 20.0, panel_y + 54.0, 14.0, Color::new(0.5, 0.5, 0.6, 1.0));

            if control_count == 0 {
                let hint = "chaikin by @zbourazz && @ybouchra";
                let tw = measure_text(hint, None, 18, 1.0).width;
                draw_text(
                    hint,
                    (w - tw) / 2.0,
                    h / 2.0 - 20.0,
                    18.0,
                    Color::new(0.6, 0.6, 0.7, 0.7),
                );
            }
        }
        AppState::Animating => {
            let step_text = format!("STEP  {step} / {MAX_STEPS}");
            draw_text(&step_text, 20.0, panel_y + 28.0, 18.0, CURVE_COLOR);
            let msg = "ESC — quit   |   C — clear & reset";
            draw_text(msg, 20.0, panel_y + 54.0, 14.0, TEXT_COLOR);
        }
    }
}

#[macroquad::main("Chaikin's Algorithm")]
async fn main() {
    let mut control_points: Vec<Vec2> = Vec::new();
    let mut state = AppState::Drawing;

    // Animation state
    let mut anim_steps: Vec<Vec<Vec2>> = Vec::new();
    let mut current_step: usize = 0; // 1-indexed during animation
    let mut step_start_time: f64 = 0.0;

    // Drag state
    let mut drag_idx: Option<usize> = None;

    loop {
        let now = get_time();
        let mouse_pos = mouse_position();
        let mouse_vec = Vec2::new(mouse_pos.0, mouse_pos.1);

        // ── Input handling ──────────────────────────────────────────────────
        if is_key_pressed(KeyCode::Escape) {
            break;
        }

        if is_key_pressed(KeyCode::C) {
            // Clear everything, go back to drawing
            control_points.clear();
            anim_steps.clear();
            current_step = 0;
            drag_idx = None;
            state = AppState::Drawing;
        }

        match state {
            AppState::Drawing => {
                // Start drag on mouse down near an existing point
                if is_mouse_button_pressed(MouseButton::Left) {
                    if let Some(idx) = find_nearest_point(&control_points, mouse_vec, 20.0) {
                        drag_idx = Some(idx);
                    } else {
                        // Place new point
                        control_points.push(mouse_vec);
                    }
                }

                // Update dragged point
                if is_mouse_button_down(MouseButton::Left) {
                    if let Some(idx) = drag_idx {
                        control_points[idx] = mouse_vec;
                    }
                }

                if is_mouse_button_released(MouseButton::Left) {
                    drag_idx = None;
                }

                // Start animation
                if is_key_pressed(KeyCode::Enter) && !control_points.is_empty() {
                    if control_points.len() >= 2 {
                        anim_steps = compute_steps(&control_points);
                        current_step = 1;
                        step_start_time = now;
                        state = AppState::Animating;
                    }
                    // Single point: stay in drawing, nothing to animate
                }
            }
            AppState::Animating => {
                // Advance steps
                let elapsed = now - step_start_time;
                if elapsed >= ANIMATION_DURATION {
                    current_step += 1;
                    step_start_time = now;
                    if current_step > MAX_STEPS {
                        // Restart
                        current_step = 1;
                    }
                }
            }
        }

        // ── Rendering ───────────────────────────────────────────────────────
        clear_background(BG_COLOR);

        // Subtle grid
        let grid_color = Color::new(1.0, 1.0, 1.0, 0.03);
        let grid_step = 40.0;
        let mut x = 0.0f32;
        while x < screen_width() {
            draw_line(x, 0.0, x, screen_height(), 1.0, grid_color);
            x += grid_step;
        }
        let mut y = 0.0f32;
        while y < screen_height() {
            draw_line(0.0, y, screen_width(), y, 1.0, grid_color);
            y += grid_step;
        }

        match state {
            AppState::Drawing => {
                draw_control_points(&control_points, drag_idx);
            }
            AppState::Animating => {
                // Draw original control polygon dimly
                draw_control_points(&control_points, None);

                // Draw the current Chaikin step curve
                if current_step > 0 && current_step <= anim_steps.len() {
                    let curve = &anim_steps[current_step - 1];
                    // Interpolation alpha for smooth reveal (optional fade-in)
                    let elapsed = (now - step_start_time) as f32;
                    let _alpha = (elapsed / ANIMATION_DURATION as f32).min(1.0);

                    draw_polyline(curve, CURVE_COLOR, CURVE_THICKNESS);

                    // Draw small dots on curve points for intermediate steps
                    if current_step < MAX_STEPS {
                        for &pt in curve.iter() {
                            draw_circle(pt.x, pt.y, 2.5, Color::new(0.25, 0.75, 0.95, 0.4));
                        }
                    }
                }
            }
        }

        // Draw HUD
        let display_step = if state == AppState::Animating { current_step } else { 0 };
        draw_hud(&state, display_step, control_points.len());

        next_frame().await;
    }
}