use lumora_core::AnimationStyle;

#[derive(Debug, Clone, Copy)]
pub struct SpringValue {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
}

impl SpringValue {
    pub const fn new(initial: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
        }
    }

    pub fn reset(&mut self, v: f32) {
        self.value = v;
        self.target = v;
        self.velocity = 0.0;
    }

    pub fn step(&mut self, mut total_dt: f32, stiffness: f32, damping: f32) {
        const FIXED_DT: f32 = 0.0005;
        total_dt = total_dt.clamp(0.0, 0.05);
        while total_dt > 0.0 {
            let dt = total_dt.min(FIXED_DT);
            let displacement = self.value - self.target;
            let acceleration = -stiffness * displacement - damping * self.velocity;
            self.velocity += acceleration * dt;
            self.value += self.velocity * dt;
            total_dt -= dt;
        }
        if (self.value - self.target).abs() < 0.02 && self.velocity.abs() < 0.02 {
            self.value = self.target;
            self.velocity = 0.0;
        }
    }

    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 0.05 && self.velocity.abs() < 0.05
    }
}

pub fn spring_params(style: AnimationStyle, speed: f32) -> (f32, f32) {
    let sp = speed.clamp(0.4, 2.5);
    let (base_k, base_d) = match style {
        AnimationStyle::Smooth => (210.0, 29.0),
        AnimationStyle::Default => (290.0, 28.0),
        AnimationStyle::Bouncy => (360.0, 21.0),
        AnimationStyle::Snappy => (460.0, 36.0),
    };
    (base_k * sp * sp, base_d * sp)
}
