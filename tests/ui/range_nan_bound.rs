use vetter::Validate;

#[derive(Validate)]
struct Reading {
    #[validate(range(min = f64::NAN))]
    low: f64,
    #[validate(range(max = f32::NAN))]
    high: f32,
}

fn main() {}
