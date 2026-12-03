pub fn game_clock(t: f32) -> (u32, u32) {
    let minutes = (t.rem_euclid(1.0) * 24.0 * 60.0).floor() as u32 % (24 * 60);
    (minutes / 60, minutes % 60)
}
