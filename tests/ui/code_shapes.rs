#[derive(vetter::Code)]
struct Plain;

#[derive(vetter::Code)]
enum WithFields {
    Unit,
    Tuple(u8),
    Named { reason: String },
}

#[derive(vetter::Code)]
union Raw {
    code: u8,
}

fn main() {}
