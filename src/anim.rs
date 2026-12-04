/// Damped spring: gives a natural motion and retargets smoothly when the
/// target changes mid-animation (quick hover in/out).
pub struct Spring {
    pub value: f32,
    pub target: f32,
    velocity: f32,
    stiffness: f32,
    damping: f32,
}

impl Spring {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            target: value,
            velocity: 0.0,
            stiffness: 320.0,
            // Slightly underdamped: small bounce at the end of the motion.
            damping: 26.0,
        }
    }

    /// Advances the simulation by `dt` seconds. Returns `false` once at rest.
    pub fn step(&mut self, dt: f32) -> bool {
        let force = self.stiffness * (self.target - self.value) - self.damping * self.velocity;
        self.velocity += force * dt;
        self.value += self.velocity * dt;

        let settled = (self.target - self.value).abs() < 1e-3 && self.velocity.abs() < 1e-2;
        if settled {
            self.value = self.target;
            self.velocity = 0.0;
        }
        !settled
    }
}
